//! 图片旋转角度：按图片文件记住「转正」的角度。
//!
//! 手册一页上常常横竖混排，同一张扫描件要转 90° 才好读；角度记在
//! `carre/data/image_rotation.json` 里跟着数据走。

use super::*;

// ---------------------------------------------------------------------------
// 图片旋转角度（视图里转正一次，之后就记住）
// ---------------------------------------------------------------------------
//
// 手册一页上常常横竖混排，同一张扫描件要转 90° 才好读。以前旋转只是**当次**
// 有效：切走再回来又躺平了，裁剪时还得再转一遍。这里把角度按图片文件记下来，
// `carre/data/image_rotation.json` 里一行一个文件，跟着数据走、可以手改。
//
// 键用「相对 carre/data/specs/ 的路径」（正斜杠），这样整个数据目录搬家也不会失配；
// 不在 specs 目录里的图（用户自己选的外部文件）就用绝对路径。

/// 旋转记录的键。
pub fn rotation_key(path: &Path) -> String {
    let base = paths::specs_dir();
    match path.strip_prefix(&base) {
        Ok(rel) => rel.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

/// 读全部记录（文件缺失 / 损坏 → 空表，绝不 panic）。
pub fn load_rotations() -> BTreeMap<String, i64> {
    let Ok(text) = std::fs::read_to_string(paths::image_rotation_file()) else {
        return BTreeMap::new();
    };
    let Ok(data) = serde_json::from_str::<Value>(&text) else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    if let Some(map) = data.get("旋转").and_then(Value::as_object) {
        for (key, value) in map {
            if let Some(deg) = value.as_i64() {
                if deg % 90 == 0 {
                    out.insert(key.clone(), deg.rem_euclid(360));
                }
            }
        }
    }
    out
}

/// 这张图记录过的角度；没记录时返回 `None`（调用方决定默认值）。
pub fn rotation_of(path: &Path) -> Option<u32> {
    load_rotations()
        .get(&rotation_key(path))
        .map(|deg| (*deg).rem_euclid(360) as u32)
}

/// 记下一个角度。
///
/// **0 也会记**：「正放」是一个明确的选择，不能被「没记录 → 用默认 90°」
/// 悄悄盖回去（标准件图默认是转 90° 的，转回正放正是要覆盖这个默认）。
pub fn set_rotation(path: &Path, degrees: u32) -> Result<(), String> {
    let key = rotation_key(path);
    let mut all = load_rotations();
    let degrees = degrees % 360;
    if degrees % 90 != 0 {
        return Err(format!("只支持 90° 的整数倍（收到 {degrees}°）"));
    }
    let previous = all.insert(key, degrees as i64);
    if previous == Some(degrees as i64) {
        return Ok(()); // 值没变：不必重写文件
    }
    let mut root = serde_json::Map::new();
    root.insert(
        "_meta".into(),
        serde_json::json!({
            "说明": "图片旋转角度：相对 carre/data/specs/ 的路径 → 角度（0/90/180/270）。\
                     在「标准件目录」里点「旋转」时自动记录，手改立即生效。"
        }),
    );
    root.insert(
        "旋转".into(),
        serde_json::to_value(&all).map_err(|e| format!("序列化旋转记录失败：{e}"))?,
    );
    let text = serde_json::to_string_pretty(&Value::Object(root))
        .map_err(|e| format!("序列化旋转记录失败：{e}"))?;
    crate::catalog::write_atomic(
        &paths::image_rotation_file(),
        format!("{text}\n").as_bytes(),
    )
}
