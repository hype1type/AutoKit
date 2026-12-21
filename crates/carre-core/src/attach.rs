//! 附件块：文件怎么进一条记录、怎么再打开。
//!
//! 两种模式由模板配（存在块的 `选项[0]`，见 [`crate::block::AttachMode`]）：
//!
//! - **链接**：块里只记原文件的绝对路径。文件留在原地，适合「图纸就在共享盘上，
//!   一份几十兆的 STEP 不该每条记录再存一份」；代价是文件被挪走、换台机器就断。
//! - **复制**：拷进 `data/pages/media/<页名>/`，块里记相对路径（`media/…`）。
//!   数据能跟着数据目录走、拷给别人也打得开；代价是占空间。
//!
//! 为什么不直接写在 `media.rs`：那里是给**图**用的（缩略图、旋转、裁剪都按图片来），
//! 而附件的「打开 / 还在不在」与图无关。但**目录与相对路径写法是同一套**
//! （`media::media_dir` / `media::stored_form`），所以页面改名、删页回收、
//! 路径重写这些既有能力对附件同样生效，不用再写一遍。
//!
//! 一个刻意的差别：图片落地名带内容指纹（`IMG_0001-1a2b3c4d.jpg`），因为图库里
//! 同名不同图很常见；附件**保留原名**（`Q320 图纸.pdf`），重名才 `-2`、`-3`
//! 往后排 —— 用户要认的是文件名，不是指纹。

use std::path::{Path, PathBuf};

use crate::block::AttachMode;
use crate::media;

/// 把选中的文件按模式变成「该写进块里的值」。
///
/// 任一个文件不在就整体报错（先别写一半）：选完文件才提示「刚才那批里有一份没了」
/// 比悄悄少挂一个更糟。
pub fn add(page: &str, mode: AttachMode, sources: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for raw in sources {
        let text = raw.trim();
        if text.is_empty() {
            continue;
        }
        let source = PathBuf::from(text);
        if !source.is_file() {
            return Err(format!("找不到这个文件：{text}"));
        }
        let value = match mode {
            AttachMode::Link => link(&source),
            AttachMode::Copy => {
                let target = copy_into(&media::media_dir(page), &source)?;
                media::stored_form(&target)
            }
        };
        // 同一个文件选两次不该变成两条
        if !out.contains(&value) {
            out.push(value);
        }
    }
    if out.is_empty() {
        return Err("没有选文件".to_string());
    }
    Ok(out)
}

/// 链接模式：**绝对路径 + 正斜杠**。
///
/// 正斜杠是块里统一的写法（老数据、`media/…`、导出都用它）；Windows 的 `\`
/// 在 JSON 里要转义，混着两种写法的人一多，比对路径就永远对不上。
pub fn link(path: &Path) -> String {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        // 相对路径按当前工作目录补全；补不全就原样留着，让人看见错在哪
        std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
    };
    absolute.to_string_lossy().replace('\\', "/")
}

/// 复制模式：把文件拷进 `dir`，返回拷过去的**真实路径**。
///
/// 命名规则：保留原名；重名且内容不同就 `图纸-2.pdf`；同名同内容视为已经拷过，
/// 直接复用（选第二次不会多出一份）。
pub fn copy_into(dir: &Path, source: &Path) -> Result<PathBuf, String> {
    if source.parent() == Some(dir) {
        return Ok(source.to_path_buf());
    }
    let bytes = std::fs::read(source).map_err(|err| format!("读不了源文件：{err}"))?;
    std::fs::create_dir_all(dir).map_err(|err| format!("建不了附件目录：{err}"))?;

    let target = dir.join(free_name(dir, source, &bytes));
    if !target.is_file() {
        std::fs::write(&target, &bytes).map_err(|err| format!("拷不进数据目录：{err}"))?;
    }
    Ok(target)
}

/// 挑一个不撞车的文件名（同名同内容算「已经有了」）。
fn free_name(dir: &Path, source: &Path, bytes: &[u8]) -> String {
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "附件".to_string());
    let stem = media::sanitize_stem(&stem);
    let ext = source
        .extension()
        .map(|ext| format!(".{}", ext.to_string_lossy().to_lowercase()))
        .unwrap_or_default();

    for index in 1..1000 {
        let name = if index == 1 {
            format!("{stem}{ext}")
        } else {
            format!("{stem}-{index}{ext}")
        };
        let target = dir.join(&name);
        if !target.exists() {
            return name;
        }
        if std::fs::read(&target)
            .map(|old| old == bytes)
            .unwrap_or(false)
        {
            return name;
        }
    }
    // 一千个同名的极端情况：带时间戳总能落一个，不在这里死循环
    format!("{stem}-{}{ext}", chrono::Local::now().format("%H%M%S%3f"))
}

/// 块里的值 → 真实路径（`media/…` 按数据目录拼，绝对路径原样返回）。
pub fn resolve(stored: &str) -> PathBuf {
    media::resolve(stored)
}

/// 这个附件现在还在不在。
///
/// 链接模式必须查：文件被挪走 / 换台机器之后，记录本身没坏，但打不开了 ——
/// 界面上要标出来，而不是点了没反应让人以为程序坏了。
pub fn exists(stored: &str) -> bool {
    resolve(stored).is_file()
}

/// 一批附件里哪些找不到了（与输入等长，`true` = 失效）。
pub fn missing(paths: &[String]) -> Vec<bool> {
    paths.iter().map(|path| !exists(path)).collect()
}

#[cfg(test)]
#[path = "attach_tests.rs"]
mod tests;
