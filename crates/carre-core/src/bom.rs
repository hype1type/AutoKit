//! BOM 清单：把 CATIA 产品树收成「结构树」和「汇总表」两种看法。
//!
//! 核心只有一条规则：**同一父装配下、同一零件号的实例合并成一行**。
//! 产品结构里没有「数量」字段（重复件就是多个实例 `Q32005.1` / `Q32005.2`），
//! 所以数量只能数。
//!
//! 为什么必须按父装配分组（用户反馈过「不同装配体下面的零件数量要分开算」）：
//! 以前是全树按零件号一把合并，「支架总成里有 3 个螺栓」和「门总成里有 4 个螺栓」
//! 会变成一行「7 个螺栓」，看不出谁装的、也没法和图纸上的分总成对账。
//! 现在树是主数据，汇总表是从树**推**出来的（`flatten`），两种看法天然一致。
//!
//! 数量两个字要给两个数：
//! * `quantity` **本层用量** —— 一个父件下装几个（装 B 时按 3 个备料）；
//! * `total` **累计用量** —— 整台总成实际要几个（A 装 2 个 B → 6 个）。
//! 两个都对，用途不同，界面上两列都显示。
//!
//! ## 名称和零件号是两回事，不许互相顶
//!
//! 用户反馈过两次「零件号显示的是实例名」，根子都在兜底太热心：
//!
//! * **名称** = 实例名去掉末尾 `.N`（`支架.1` → `支架`），即 CATIA 树里那一行。
//!   不做任何「像不像名称」的判断 —— `Part1` 也可能真是某个件在树里的名字；
//!   标准件的实例名就是编号（`Q32005.1` → `Q32005`），界面会拿零件号去标准件库里
//!   换成目录名（见 `ui/src/ui/bom.ts` 的 `displayName`）。
//! * **零件号** = CATIA 的 `PartNumber`；读不到就用**文件名去扩展名**
//!   （`ABC-123.CATPart` → `ABC-123`，见 [`document_stem`]，读取侧负责）。
//!   **两者都没有就留空**，界面显示「—」并给警告。
//!
//! 最后这一点是刻意的：以前零件号为空时会退回实例名，于是编号列里出现
//! 「支架总成」这种名字，看着像读到了、其实什么都没读到。留空至少一眼看得出缺什么。
//! 合并仍然照常 —— 索引键（[`merge_key`]）可以退回实例名，**显示用的编号不行**。
//!
//! 还有一条：同零件号出现多个不同名称 → **全部保留，用 `/` 隔开**（`螺栓/垫圈`），
//! 另记一条警告让人核对。零件号相同就是同一个件，名字不同多半是各装配里起名不一致 ——
//! 丢掉其中一个，看清单的人就再也看不到那个名字了；但差异本身要指出来。

/// 读取侧交过来的**原始**树节点：一条 = 产品树里一个实例，不做任何合并。
///
/// 为什么用树而不是扁平列表：合并要按父装配分组，路径信息在扁平列表里只能靠
/// 一串字符串拼，重建时极易错位；直接给树，分组就是「同一个 children 集合」。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawNode {
    /// 实例名：CATIA 树里那一行，如 `Q32005.1`。名称也从它来（去掉末尾 `.N`）。
    pub instance: String,
    /// 产品零件编号（`Product.PartNumber`；读不到时退到被引用部件的编号 / 文件名）。
    /// 可为空 —— 空就是空，读取侧不会拿部件名来凑（见模块文档）。
    pub part_number: String,
    /// 这个实例指向的**磁盘文件全路径**（`...\D015\34\ABC-123.CATPart`）。
    ///
    /// 路径页（`路径`）用它核对「件是指到哪个目录的」；读不到就留空 —— 路径是
    /// 补充信息，缺了不影响清单本身（老版本存的值里压根没有这一项）。
    pub path: String,
    /// 下面还有子件。**不展开时也要有这个标记**（只看 Products.Count，不递归）——
    /// 界面靠它标「装配」，合计零件数时要跳过。
    pub assembly: bool,
    pub children: Vec<RawNode>,
}

impl RawNode {
    /// 叶子零件（没有子件）。
    pub fn part(instance: impl Into<String>, part_number: impl Into<String>) -> Self {
        Self {
            instance: instance.into(),
            part_number: part_number.into(),
            path: String::new(),
            assembly: false,
            children: Vec::new(),
        }
    }

    /// 装配：`children` 是这一层装的东西。
    pub fn assembly(
        instance: impl Into<String>,
        part_number: impl Into<String>,
        children: Vec<RawNode>,
    ) -> Self {
        Self {
            instance: instance.into(),
            part_number: part_number.into(),
            path: String::new(),
            assembly: !children.is_empty(),
            children,
        }
    }

    /// 带上这个件在磁盘上的全路径（读取侧用，路径页要它）。
    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = path.into();
        self
    }
}

/// 合并后的树节点（同一父下同零件号的实例已并成一条）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    /// **显示用的零件号**：只放真编号（`PartNumber` 或文件名），读不到就是空串。
    /// 不拿实例名顶 —— 合并用的键是另一回事（见 `Group::key`）。
    pub part_number: String,
    /// 显示名 = 实例名去 `.N`。同零件号出现多个不同名称时按 `A/B` 拼起来
    /// （见 [`absorb_name`]）。
    pub name: String,
    /// 本层用量：这个父件下面装了几个。
    pub quantity: usize,
    /// 累计用量：本层 × 祖先链上每一层的用量。
    pub total: usize,
    /// 是不是装配（下面还有子件）。
    pub assembly: bool,
    /// 这一行由哪些实例合来的（界面悬停显示，不单独占一列）。
    pub instances: Vec<String>,
    /// 这一行指向的磁盘文件（去重、保序）。正常只有一条；**一条零件号指向两个
    /// 不同文件**时才有多条 —— 那正是路径页要人核对的情况，所以不许在这里合并成一条。
    pub paths: Vec<String>,
    pub children: Vec<Node>,
}

/// 汇总表的一行（全树按零件号合并，`quantity` 是整台总成的累计用量）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub part_number: String,
    /// 名称；跨装配出现多个叫法时同样按 `A/B` 拼起来。
    pub name: String,
    pub quantity: usize,
    pub instances: Vec<String>,
    /// 这一行是不是装配（界面上标一下，合计不计入它）。
    pub assembly: bool,
}

/// 原始树 → 合并树。返回（树，警告）。
///
/// 行序 = **首次出现的顺序**，不重新排序：图纸上的 BOM 就是按装配顺序编的，
/// 按字母序重排反而要重新对号。
///
/// 同零件号的多份实例引用的是**同一个部件**，所以子件只递归一次、用量靠乘法：
/// B 在 A 下出现 20 次时，B 的子树只遍历一遍（以前是逐实例遍历，同一个子装配
/// 要重新走 20 遍，深装配上慢得明显）。
pub fn build(raw: &[RawNode]) -> (Vec<Node>, Vec<String>) {
    let mut issues = Issues::default();
    let tree = build_level(raw, 1, &mut issues);
    if issues.nameless > 0 {
        issues.notes.push(format!(
            "有 {} 个实例既没有零件号、实例名也取不到，已各占一行，没有合并",
            issues.nameless
        ));
    }
    (tree, issues.notes)
}

/// 合并树 → 汇总表。
///
/// 数量用 `total`（累计），所以汇总表和树回答的是同一个问题：「整台总成要几个」。
/// 装配行也在表里（标 `assembly`），界面的合计会把它扣掉 —— 它的零件已经单独数过。
pub fn flatten(tree: &[Node]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let mut index: Vec<(String, usize)> = Vec::new();
    flatten_into(tree, &mut rows, &mut index);
    rows
}

fn flatten_into(nodes: &[Node], rows: &mut Vec<Row>, index: &mut Vec<(String, usize)>) {
    for node in nodes {
        let lower = node.part_number.to_lowercase();
        let found = if node.part_number.is_empty() {
            None
        } else {
            index
                .iter()
                .find(|(seen, _)| *seen == lower)
                .map(|(_, at)| *at)
        };
        match found {
            Some(at) => {
                let row = &mut rows[at];
                row.quantity += node.total;
                row.assembly = row.assembly || node.assembly;
                // 跨父装配合并：同一个零件号在不同总成里叫法不同时，名称也要并起来
                row.name = absorb_name(&row.name, &node.name);
                for name in &node.instances {
                    if !name.is_empty() {
                        row.instances.push(name.clone());
                    }
                }
            }
            None => {
                if !node.part_number.is_empty() {
                    index.push((lower, rows.len()));
                }
                rows.push(Row {
                    part_number: node.part_number.clone(),
                    name: node.name.clone(),
                    quantity: node.total,
                    instances: node.instances.clone(),
                    assembly: node.assembly,
                });
            }
        }
        flatten_into(&node.children, rows, index);
    }
}

// ------------------------------------------------------------------ 合并一层

/// 一层分组的中间结果。`children` 存**原始下标**而不是引用：
/// 分组循环要可变借用 `issues`，同时借 `raw` 的切片在 Rust 里绕不过去。
struct Group {
    /// 合并键：真编号优先，为空时退回实例名去 `.N`（只影响合并，不上界面）。
    key: String,
    /// 显示用的零件号：真编号，可能为空。
    part_number: String,
    name: String,
    /// 同名不同件：这一组出现过不止一个名称（`name` 里已经是 `A/B` 形状）。
    conflict: bool,
    count: usize,
    assembly: bool,
    instances: Vec<String>,
    /// 组内出现过的文件路径（去重、保序；路径读不到就不进这里）。
    paths: Vec<String>,
    /// 组内第一个带子件的节点（同零件号的实例引用同一个部件，取一份就够）。
    children_at: Option<usize>,
}

#[derive(Default)]
struct Issues {
    /// 连实例名都没有的实例数
    nameless: usize,
    notes: Vec<String>,
}

fn build_level(raw: &[RawNode], parent_total: usize, issues: &mut Issues) -> Vec<Node> {
    let mut groups: Vec<Group> = Vec::new();
    let mut index: Vec<(String, usize)> = Vec::new();

    for (at, item) in raw.iter().enumerate() {
        let instance = item.instance.trim();
        // 两把钥匙：`key` 只管合并（可以退回实例名），`part_number` 上界面（不许退）
        let part_number = item.part_number.trim().to_string();
        let key = merge_key(part_number.as_str(), instance);
        if key.is_empty() {
            issues.nameless += 1;
            // 空键不合并：每个无名件单独一行，宁可重复也不要把它们攒成一行
        }
        // 名称直接用实例名：树里那一行写什么就叫什么，不做真假判断
        let name = instance_no_suffix(instance);
        let instance = instance.to_string();
        let path = item.path.trim().to_string();

        let found = if key.is_empty() {
            None
        } else {
            let lower = key.to_lowercase();
            index
                .iter()
                .find(|(seen, _)| *seen == lower)
                .map(|(_, at)| *at)
        };

        if let Some(pos) = found {
            let group = &mut groups[pos];
            group.count += 1;
            group.assembly = group.assembly || item.assembly;
            if !instance.is_empty() {
                group.instances.push(instance);
            }
            // 同号不同文件：两条都留着（路径页就是拿这个差异去核对的），
            // 比较时忽略大小写（Windows 路径）并去重，免得同一份出现两次
            if !path.is_empty()
                && !group
                    .paths
                    .iter()
                    .any(|seen| seen.eq_ignore_ascii_case(&path))
            {
                group.paths.push(path.clone());
            }
            let merged = absorb_name(&group.name, &name);
            if merged != group.name {
                // 已经有名字、这次又添了新的 —— 这才是「同号不同名」。
                // 首次补名（原来空着）不算冲突。
                group.conflict = group.conflict || !group.name.is_empty();
                group.name = merged;
            }
            if group.children_at.is_none() && !item.children.is_empty() {
                group.children_at = Some(at);
            }
        } else {
            if !key.is_empty() {
                index.push((key.to_lowercase(), groups.len()));
            }
            groups.push(Group {
                key,
                part_number,
                name,
                conflict: false,
                count: 1,
                assembly: item.assembly,
                instances: if instance.is_empty() {
                    Vec::new()
                } else {
                    vec![instance]
                },
                paths: if path.is_empty() {
                    Vec::new()
                } else {
                    vec![path]
                },
                children_at: if item.children.is_empty() {
                    None
                } else {
                    Some(at)
                },
            });
        }
    }

    groups
        .into_iter()
        .map(|group| {
            if group.conflict {
                let note = format!(
                    "零件号 {} 有多个名称，已合并显示：「{}」（请核对是不是同一个零件）",
                    group.key, group.name
                );
                if !issues.notes.contains(&note) {
                    issues.notes.push(note);
                }
            }
            let total = parent_total.saturating_mul(group.count);
            let children = match group.children_at {
                Some(at) => build_level(&raw[at].children, total, issues),
                None => Vec::new(),
            };
            Node {
                part_number: group.part_number,
                name: group.name,
                quantity: group.count,
                total,
                assembly: group.assembly,
                instances: group.instances,
                paths: group.paths,
                children,
            }
        })
        .collect()
}

/// 合并键：真实零件号优先，为空时退回实例名去掉 `.N`；两者都没有就是空串。
///
/// **只管合并，不要拿它当零件号显示** —— 「支架.1 / 支架.2 合到一行」需要这个键，
/// 但界面上那一列必须空着（用户反馈过两次编号列里出现名字）。
///
/// **读取侧也要用它**：同一个子装配在一个父下出现 20 次时，只递归展开第一个
/// （其余直接复制数量），靠这个键去重。两边算法必须一致 —— 不一致会出现
/// 「第一个实例没展开、后面的被当成已展开跳过」，那个子装配就整个空了。
pub fn merge_key(part_number: &str, instance: &str) -> String {
    let number = part_number.trim();
    if !number.is_empty() {
        return number.to_string();
    }
    instance_no_suffix(instance)
}

/// 文档名 → 零件号候选：`ABC-123.CATPart` → `Some("ABC-123")`。
///
/// 和 [`document_stem`] 的区别：**只认真正的 CATIA 文件名**（`.CATPart` /
/// `.CATProduct`）。读取侧的第二条路要用它 —— 个别 CATIA 版本上
/// `ReferenceProduct.Parent` 取不到文档，只剩 `ReferenceProduct.Name`，
/// 而那可能是「支架总成」这种名字；这时候必须返回 `None`，绝不能让名字混进编号列。
pub fn document_stem_of(name: &str) -> Option<String> {
    let file = name.trim().rsplit(['\\', '/']).next().unwrap_or("").trim();
    let lower = file.to_lowercase();
    if !(lower.ends_with(".catpart") || lower.ends_with(".catproduct")) {
        return None;
    }
    let stem = document_stem(file);
    if stem.trim().is_empty() {
        None
    } else {
        Some(stem)
    }
}

/// 文档名 → 零件号候选：`ABC-123.CATPart` → `ABC-123`。
///
/// 读的那一侧拿它兜底（`Product.PartNumber` 和引用件编号都空时）：CATIA 里自研件
/// 的 `PartNumber` 常常没填，但文档名几乎总是「图号.CATPart」—— 这比引用件名字
/// （可能是个中文名「支架总成」）更接近用户想要的零件号。
///
/// 只吃**最后一段**扩展名，而且要求它是 1~12 位的字母数字**且至少含一个字母**：
/// `Q32005.1` 这种带点的编号（末尾纯数字）不能被削掉尾巴，`A.B.CATPart` 也只去掉
/// `.CATPart`。带路径时取最后一段。
pub fn document_stem(name: &str) -> String {
    let trimmed = name.trim();
    let file = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    match file.rsplit_once('.') {
        Some((head, ext))
            if !head.is_empty()
                && !ext.is_empty()
                && ext.len() <= 12
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
                && ext.chars().any(|c| c.is_ascii_alphabetic()) =>
        {
            head.to_string()
        }
        _ => file.to_string(),
    }
}

/// 两个名称并成一个：按 `/` 分段、保序去重（`螺栓` + `垫圈` → `螺栓/垫圈`）。
///
/// 用户的要求是「零件号一致、名称不一样就合并，名称全保留用 `/` 隔开」，所以这里
/// **不做任何取舍**：先出现的在前，后面新出现的追在后面。重复的段只留一份 ——
/// 同一个名字在一层里出现三次，不该变成 `支架/支架/支架`。
///
/// 逐段比较而不是整串比较：树上的名称本身可能已经是 `A/B`（上一层并过的），
/// 汇总表跨父合并会拿它跟另一个 `B/C` 并，整串比会得到 `A/B/B/C`。
fn absorb_name(current: &str, next: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for name in [current, next] {
        for part in name.split('/') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
    }
    parts.join("/")
}

/// `Q32005.2` → `Q32005`。只吃末尾的「点 + 数字」，别把编号里的点当分隔。
fn instance_no_suffix(instance: &str) -> String {
    let trimmed = instance.trim();
    match trimmed.rsplit_once('.') {
        Some((head, tail))
            if !head.is_empty() && !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit()) =>
        {
            head.to_string()
        }
        _ => trimmed.to_string(),
    }
}

#[cfg(test)]
#[path = "bom_tests.rs"]
mod tests;
