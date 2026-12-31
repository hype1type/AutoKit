//! 接插件在线补全：DJ（中线网）与 AMP（TE）两个公开资料源。
//!
//! 只做两件事：查询公开接口，把结果映射成接插件库现有字段；映射不了的字段统一写进
//! `remark`。这里不落盘、不改库，保存仍走受控写入（`plan_save_*` → `apply_change_plan`），
//! 结果里的 `planArgs` 就是可直接传给对应 `plan_save_*` 的参数草案。

use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aes::cipher::{Array, BlockCipherEncrypt, KeyInit};
use aes::Aes128;
use base64::Engine as _;
use carre_core::connector_library::{validate_part, ConnectorPart, PartFields, PartKind};
use serde_json::{json, Map, Value};

use crate::args::{opt_str, opt_usize, require_str};
use crate::service::ServiceError;

const UA: &str = "Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Mobile Safari/537.36";
const TIMEOUT: Duration = Duration::from_secs(25);
const XIANSHU_BASE: &str = "https://www.xianshu.cn";
const XIANSHU_SEARCH: &str = "https://www.xianshu.cn/api/search/get_search_data";
const TE_PRODUCTS: &str = "https://api.te.com/api/v1/recommendations/products";
const TE_SITE: &str = "https://www.te.com";
const TE_DETAIL_PREFIX: &str = "https://www.te.com.cn/chn-zh/product-";

pub fn call(name: &str, args: &Value) -> Result<Value, ServiceError> {
    match name {
        "lookup_dj_connector_part" => lookup_dj(args),
        "lookup_amp_connector_part" => lookup_amp(args),
        other => Err(ServiceError::new(
            "TOOL_NOT_FOUND",
            format!("未知工具：{other}"),
        )),
    }
}

// ---------------------------------------------------------------------------
// HTTP
// ---------------------------------------------------------------------------

fn fetch_json_text(url: &str) -> Result<(u16, String), String> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .build();
    let agent: ureq::Agent = config.into();
    let mut response = agent
        .get(url)
        .header("Accept", "application/json")
        .header("User-Agent", UA)
        .call()
        .map_err(|err| format!("请求失败：{err}"))?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|err| format!("读取响应失败：{err}"))?;
    Ok((status, body))
}

fn upstream_error(message: impl Into<String>) -> ServiceError {
    ServiceError::new("UPSTREAM_ERROR", message)
}

fn truncate_text(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars).collect();
    out.push_str("…（已截断）");
    out
}

// ---------------------------------------------------------------------------
// DJ（中线网）
// ---------------------------------------------------------------------------

const DJ_KEY: &[u8; 16] = b"xxianshuzhongguo";

/// DJ 搜索接口要求型号先做 AES-128-CBC（PKCS#7）再 Base64。
fn dj_encrypt_code(code: &str) -> String {
    let mut data = code.as_bytes().to_vec();
    let pad_len = 16 - (data.len() % 16);
    data.extend(std::iter::repeat_n(pad_len as u8, pad_len));
    let key = Array::from(*DJ_KEY);
    let cipher = Aes128::new(&key);
    let mut prev = *DJ_KEY;
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.chunks(16) {
        let mut block = [0u8; 16];
        for (index, byte) in chunk.iter().enumerate() {
            block[index] = byte ^ prev[index];
        }
        let mut arr = Array::from(block);
        cipher.encrypt_block(&mut arr);
        let encrypted: [u8; 16] = arr.into();
        out.extend_from_slice(&encrypted);
        prev = encrypted;
    }
    base64::engine::general_purpose::STANDARD.encode(out)
}

fn percent_encode(text: &str) -> String {
    let mut out = String::new();
    for byte in text.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'_' | b'.' | b'~') {
            out.push(*byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn dj_search_url(code: &str, page: u32) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let encrypted = dj_encrypt_code(code);
    format!(
        "{XIANSHU_SEARCH}?code={}&page={page}&t={now}",
        percent_encode(&encrypted)
    )
}

fn lookup_dj(args: &Value) -> Result<Value, ServiceError> {
    let keyword = require_str(args, "keyword")?;
    let mode = opt_str(args, "mode").unwrap_or_else(|| "exact".to_string());
    if !matches!(mode.as_str(), "exact" | "fuzzy") {
        return Err(ServiceError::invalid(format!(
            "mode 只能是 exact 或 fuzzy，收到「{mode}」"
        )));
    }
    let default_limit = if mode == "exact" { 10 } else { 20 };
    let limit = opt_usize(args, "limit", default_limit)?.clamp(1, 50);
    let max_pages: u32 = if mode == "exact" { 3 } else { 10 };

    let mut items: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let mut api_count: u64 = 0;
    let mut pages_fetched: u32 = 0;
    let mut has_more = false;

    for page in 1..=max_pages {
        let (status, body) = fetch_json_text(&dj_search_url(&keyword, page))
            .map_err(|err| upstream_error(format!("DJ（中线网）请求失败：{err}")))?;
        if status != 200 {
            return Err(upstream_error(format!(
                "DJ（中线网）接口返回 HTTP {status}：{}",
                truncate_text(&body, 2000)
            )));
        }
        let doc: Value = serde_json::from_str(&body).map_err(|err| {
            upstream_error(format!(
                "DJ（中线网）返回不是有效 JSON：{err}；HTTP {status}；响应：{}",
                truncate_text(&body, 2000)
            ))
        })?;
        pages_fetched = page;
        if doc.get("status").and_then(Value::as_i64) != Some(1) {
            let msg = doc
                .get("msg")
                .and_then(Value::as_str)
                .unwrap_or("接口返回失败");
            return Err(upstream_error(format!(
                "DJ（中线网）查询失败：{msg}（原始响应：{}）",
                truncate_text(&body, 2000)
            )));
        }
        api_count = doc
            .get("count")
            .and_then(Value::as_u64)
            .unwrap_or(api_count);
        let Some(data) = doc.get("data").and_then(Value::as_array) else {
            break;
        };
        if data.is_empty() {
            break;
        }
        for raw in data {
            if raw.get("view_type").and_then(Value::as_u64) != Some(1) {
                continue;
            }
            let Some(candidate) = normalize_dj(raw) else {
                continue;
            };
            let code = candidate
                .get("code")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if mode == "exact" && !code.eq_ignore_ascii_case(&keyword) {
                continue;
            }
            let key = code.to_lowercase();
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            items.push(candidate);
            if items.len() >= limit {
                has_more = true;
                break;
            }
        }
        if has_more || items.len() >= limit || data.len() < 10 {
            break;
        }
        // count 包含供应商报价，按总条数兜底判断是否已经翻完。
        let covered = u64::from(page) * 10;
        if api_count > 0 && covered >= api_count {
            break;
        }
    }

    let mut out = json!({
        "source": "dj",
        "query": keyword,
        "mode": mode,
        "apiCount": api_count,
        "pagesFetched": pages_fetched,
        "hasMore": has_more,
        "note": format!("接口共 {api_count} 条，含供应商报价；只读取 view_type=1 的数据库资料"),
        "items": items,
    });
    if items.is_empty() {
        let msg = if mode == "exact" {
            format!("接口共 {api_count} 条，未找到标准型号与「{keyword}」完全一致的条目")
        } else {
            format!("接口共 {api_count} 条，没有可用的数据库资料")
        };
        out.as_object_mut()
            .map(|obj| obj.insert("message".to_string(), json!(msg)));
    }
    Ok(out)
}

fn normalize_dj(raw: &Value) -> Option<Value> {
    let obj = raw.as_object()?;
    let code = map_text(obj, "标准型号");
    if code.is_empty() {
        return None;
    }
    let raw_type = map_text(obj, "类型");
    let brand = map_text(obj, "品牌");
    let kind = kind_from_text(&raw_type).unwrap_or(PartKind::Other);
    let series = clean_series(&map_text(obj, "片宽"));
    let cavities = obj.get("孔数").and_then(json_u32);
    let gender = normalize_gender(&map_text(obj, "公母"));
    let sealing = normalize_dj_sealing(&map_text(obj, "防水"));
    let group = if brand.is_empty() {
        "DJ".to_string()
    } else {
        brand
    };

    let mut fields = PartFields {
        code: code.clone(),
        name: String::new(),
        kind,
        group,
        series,
        cavities,
        gender,
        wire_lo: None,
        wire_hi: None,
        rated_current_ma: None,
        sealing,
        fits: Vec::new(),
        remark: String::new(),
    };
    fields.name = build_name(&fields, &raw_type);

    let detail_url = format!(
        "{XIANSHU_BASE}/ProductsDetails?xinghao={}&brand={}&type=dataCenter",
        percent_encode(&dj_encrypt_code(&code)),
        percent_encode(&map_text(obj, "品牌")),
    );
    let image_url = map_text(obj, "img_url");
    let image_url = if image_url.is_empty() {
        String::new()
    } else if image_url.starts_with("http://") || image_url.starts_with("https://") {
        image_url
    } else if image_url.starts_with('/') {
        format!("{XIANSHU_BASE}{image_url}")
    } else {
        format!("{XIANSHU_BASE}/{image_url}")
    };

    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("详情页: {detail_url}"));
    if !image_url.is_empty() {
        lines.push(format!("图片链接: {image_url}"));
    }
    // 已映射到现有字段的键不再重复写进备注；其余字段原样保留（含未知字段）。
    let mapped = [
        "标准型号",
        "品牌",
        "类型",
        "片宽",
        "公母",
        "孔数",
        "防水",
        "view_type",
        "img_url",
    ];
    for (key, value) in obj {
        if mapped.contains(&key.as_str()) {
            continue;
        }
        let text = json_text(value);
        if text.is_empty() {
            continue;
        }
        lines.push(format!("{key}: {text}"));
    }
    fields.remark = lines.join("\n");

    let extra = json!({
        "match": "dj",
        "detailUrl": detail_url,
        "imageUrl": if image_url.is_empty() { Value::Null } else { json!(image_url) },
    });
    Some(candidate_json(&fields, extra))
}

// ---------------------------------------------------------------------------
// AMP（TE）
// ---------------------------------------------------------------------------

fn te_url(code: &str, language: &str, limit: u32) -> String {
    format!(
        "{TE_PRODUCTS}/{}/similar_products?language={language}&limit={limit}&country=usa&format=jsonns&storeid=TEUSA&includeRequestedPart=Y&distributorRegion=North%20America&o=0&po=y&rand=y&disable_rollup=y&smode=pao&has_ida=y",
        percent_encode(code)
    )
}

fn lookup_amp(args: &Value) -> Result<Value, ServiceError> {
    let code = require_str(args, "code")?;
    let zh_url = te_url(&code, "zh", 20);
    let en_url = te_url(&code, "en", 1);
    let (zh_result, en_result) = std::thread::scope(|scope| {
        let zh = scope.spawn(|| fetch_json_text(&zh_url));
        let en = scope.spawn(|| fetch_json_text(&en_url));
        (
            zh.join()
                .unwrap_or_else(|_| Err("中文查询线程异常".to_string())),
            en.join()
                .unwrap_or_else(|_| Err("英文查询线程异常".to_string())),
        )
    });

    let (zh_status, zh_body) =
        zh_result.map_err(|err| upstream_error(format!("AMP（TE）主查询请求失败：{err}")))?;
    if zh_status != 200 {
        return Err(upstream_error(format!(
            "AMP（TE）接口返回 HTTP {zh_status}：{}",
            truncate_text(&zh_body, 4000)
        )));
    }
    let zh_doc: Value = serde_json::from_str(&zh_body).map_err(|err| {
        upstream_error(format!(
            "AMP（TE）返回不是有效 JSON：{err}；HTTP {zh_status}；响应：{}",
            truncate_text(&zh_body, 2000)
        ))
    })?;

    let mut note = String::new();
    let en_doc: Option<Value> = match en_result {
        Ok((200, body)) => match serde_json::from_str::<Value>(&body) {
            Ok(value) => Some(value),
            Err(_) => {
                note = "英文参数请求返回非 JSON，已忽略，不影响主查询".to_string();
                None
            }
        },
        Ok((status, _)) => {
            note = format!("英文参数请求返回 HTTP {status}，已忽略，不影响主查询");
            None
        }
        Err(_) => {
            note = "英文参数请求失败，已忽略，不影响主查询".to_string();
            None
        }
    };

    let result = build_amp_result(&code, &zh_doc, en_doc.as_ref(), &note);
    Ok(result)
}

fn build_amp_result(code: &str, zh_doc: &Value, en_doc: Option<&Value>, note: &str) -> Value {
    let zh_products = te_products(zh_doc);
    let en_products = en_doc.map(te_products).unwrap_or_default();
    if zh_products.is_empty() {
        return json!({
            "source": "amp",
            "query": code,
            "item": Value::Null,
            "similar": [],
            "note": if note.is_empty() { "AMP（TE）接口没有返回产品".to_string() } else { format!("{note}；AMP（TE）接口没有返回产品") },
        });
    }

    let requested = zh_products
        .iter()
        .position(|product| product_code(product).eq_ignore_ascii_case(code))
        .unwrap_or(0);
    let en_main = en_products
        .iter()
        .find(|product| product_code(product).eq_ignore_ascii_case(code))
        .copied()
        .or_else(|| en_products.first().copied());
    let en_features = en_main.map(|product| features_from_product(product, None));

    let main_features = features_from_product(zh_products[requested], en_features.as_deref());
    let main = normalize_te_product(zh_products[requested], code, main_features, "requested");
    let similar: Vec<Value> = zh_products
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != requested)
        .take(10)
        .map(|(_, product)| {
            let features = features_from_product(product, None);
            normalize_te_product(product, code, features, "similar")
        })
        .collect();

    json!({
        "source": "amp",
        "query": code,
        "item": main,
        "similar": similar,
        "note": if note.is_empty() { "已忽略 related-products 对配/配套/关联接口".to_string() } else { format!("{note}；已忽略 related-products 对配/配套/关联接口") },
    })
}

fn te_products(doc: &Value) -> Vec<&Value> {
    doc.pointer("/results/products")
        .and_then(Value::as_array)
        .or_else(|| doc.get("products").and_then(Value::as_array))
        .map(|items| items.iter().collect())
        .unwrap_or_default()
}

fn product_code(product: &Value) -> String {
    obj_text(
        product,
        &["tcpn", "partNumber", "documentPartNumber", "productNumber"],
    )
}

#[derive(Debug, Clone, Default)]
struct TeFeature {
    group: String,
    name: String,
    name_en: String,
    value: String,
    unit: String,
    key: String,
}

fn features_from_product(product: &Value, en_features: Option<&[TeFeature]>) -> Vec<TeFeature> {
    let mut out = Vec::new();
    if let Some(groups) = product.get("featureGroups").and_then(Value::as_array) {
        for group in groups {
            let group_name = obj_text(group, &["groupName", "name", "label", "title", "group"]);
            let features = group
                .get("features")
                .and_then(Value::as_array)
                .or_else(|| group.get("items").and_then(Value::as_array));
            if let Some(features) = features {
                for raw in features {
                    if let Some(feature) = parse_feature(raw, &group_name) {
                        out.push(feature);
                    }
                }
            }
        }
    }
    if out.is_empty() {
        if let Some(features) = product.get("features").and_then(Value::as_array) {
            for raw in features {
                if let Some(feature) = parse_feature(raw, "") {
                    out.push(feature);
                }
            }
        }
    }
    if let Some(en) = en_features {
        let by_key: HashMap<String, String> = en
            .iter()
            .filter(|feature| !feature.key.is_empty())
            .map(|feature| (feature.key.to_lowercase(), feature.name.clone()))
            .collect();
        for (index, feature) in out.iter_mut().enumerate() {
            let paired = if !feature.key.is_empty() {
                by_key.get(&feature.key.to_lowercase()).cloned()
            } else {
                None
            }
            .or_else(|| en.get(index).map(|other| other.name.clone()))
            .unwrap_or_default();
            if !paired.is_empty() {
                feature.name_en = paired;
            }
        }
    }
    out
}

fn parse_feature(raw: &Value, group: &str) -> Option<TeFeature> {
    let obj = raw.as_object()?;
    let name = obj_text_value(
        obj,
        &[
            "name",
            "featureName",
            "label",
            "displayName",
            "attributeName",
            "featureLabel",
            "attribute",
        ],
    );
    let value = obj_first_value(
        obj,
        &[
            "value",
            "featureValue",
            "displayValue",
            "attributeValue",
            "valueDisplay",
        ],
    );
    if name.is_empty() && value.is_empty() {
        return None;
    }
    let unit = obj_text_value(obj, &["unit", "featureUnit", "uom", "units"]);
    let key = obj_text_value(
        obj,
        &["featureCode", "featureId", "code", "id", "attributeCode"],
    );
    Some(TeFeature {
        group: group.to_string(),
        name,
        name_en: String::new(),
        value,
        unit,
        key,
    })
}

#[derive(Default)]
struct MappedFlags {
    cavities: bool,
    gender: bool,
    sealing: bool,
    series: bool,
    wire: bool,
    current: bool,
}

fn normalize_te_product(
    product: &Value,
    query_code: &str,
    features: Vec<TeFeature>,
    match_kind: &str,
) -> Value {
    let raw_code = product_code(product);
    let code = if raw_code.is_empty() {
        query_code.to_string()
    } else {
        raw_code
    };
    let friendly = obj_text(product, &["friendlyDescription"]);
    let description = obj_text(product, &["description", "productDescription"]);
    let name = if !friendly.is_empty() {
        friendly
    } else if !description.is_empty() {
        description.clone()
    } else {
        code.clone()
    };
    let brand = obj_text(product, &["brand", "manufacturer", "brandName"]);
    let group = if brand.is_empty() {
        "AMP".to_string()
    } else {
        brand
    };
    let status = obj_text(product, &["status", "productStatus"]);
    let rohs = json_text_or_empty(product.get("rohsCompliance"));
    let elv = json_text_or_empty(product.get("elvCompliance"));
    let crumb = crumb_text(product.get("crumbTrail"));

    let mut blob = format!("{name} {description} {crumb}");
    for feature in &features {
        blob.push(' ');
        blob.push_str(&feature.value);
    }
    let kind = kind_from_text(&blob).unwrap_or(PartKind::Other);

    let mut fields = PartFields {
        code: code.clone(),
        name: name.clone(),
        kind,
        group,
        series: String::new(),
        cavities: None,
        gender: String::new(),
        wire_lo: None,
        wire_hi: None,
        rated_current_ma: None,
        sealing: String::new(),
        fits: Vec::new(),
        remark: String::new(),
    };
    let mut flags = MappedFlags::default();
    let mut mapped_flags = vec![false; features.len()];
    for (index, feature) in features.iter().enumerate() {
        if map_te_feature(feature, &mut fields, &mut flags) {
            mapped_flags[index] = true;
        }
    }
    if fields.name.trim().is_empty() {
        fields.name = build_name(&fields, "");
    }

    let detail_url = format!("{TE_DETAIL_PREFIX}{}.html", percent_encode(&code));
    let image_url = te_image_url(product);
    let documents = te_documents(product);

    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("详情页: {detail_url}"));
    if !image_url.is_empty() {
        lines.push(format!("图片: {image_url}"));
    }
    if !status.is_empty() {
        lines.push(format!("状态: {status}"));
    }
    if !rohs.is_empty() || !elv.is_empty() {
        let mut bits = Vec::new();
        if !rohs.is_empty() {
            bits.push(format!("RoHS={rohs}"));
        }
        if !elv.is_empty() {
            bits.push(format!("ELV={elv}"));
        }
        lines.push(format!("合规: {}", bits.join(" / ")));
    }
    if !crumb.is_empty() {
        lines.push(format!("分类: {crumb}"));
    }
    for doc in &documents {
        let filename = doc
            .get("filename")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let format = doc
            .get("format")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let doc_type = doc.get("type").and_then(Value::as_str).unwrap_or_default();
        let url = doc.get("url").and_then(Value::as_str).unwrap_or_default();
        let label = [doc_type, format]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("/");
        if let Some(line) = [
            (!filename.is_empty()).then(|| format!("文档: {filename}")),
            (!label.is_empty()).then(|| format!("[{label}]")),
            (!url.is_empty()).then(|| url.to_string()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .into_iter()
        .reduce(|a, b| format!("{a} {b}"))
        {
            lines.push(line);
        }
    }
    for (index, feature) in features.iter().enumerate() {
        if mapped_flags[index] {
            continue;
        }
        let label = if !feature.name.is_empty() {
            feature.name.clone()
        } else {
            feature.name_en.clone()
        };
        if label.is_empty() && feature.value.is_empty() {
            continue;
        }
        let value = if feature.unit.is_empty() {
            feature.value.clone()
        } else if feature.value.is_empty() {
            feature.unit.clone()
        } else {
            format!("{} {}", feature.value, feature.unit)
        };
        let group_prefix = if feature.group.is_empty() {
            String::new()
        } else {
            format!("{} / ", feature.group)
        };
        lines.push(format!("参数·{group_prefix}{label}: {value}"));
    }
    fields.remark = lines.join("\n");

    let extra = json!({
        "match": match_kind,
        "detailUrl": detail_url,
        "imageUrl": if image_url.is_empty() { Value::Null } else { json!(image_url) },
        "documents": documents,
    });
    candidate_json(&fields, extra)
}

fn te_image_url(product: &Value) -> String {
    let Some(images) = product.get("images").and_then(Value::as_array) else {
        return String::new();
    };
    for image in images {
        let raw = if let Some(text) = image.as_str() {
            text.trim().to_string()
        } else {
            obj_text(image, &["imageUrl", "url", "src"])
        };
        if raw.is_empty() {
            continue;
        }
        return if raw.starts_with("http://") || raw.starts_with("https://") {
            raw
        } else if raw.starts_with('/') {
            format!("{TE_SITE}{raw}")
        } else {
            format!("{TE_SITE}/{raw}")
        };
    }
    String::new()
}

fn te_documents(product: &Value) -> Vec<Value> {
    let Some(docs) = product.get("documents").and_then(Value::as_array) else {
        return Vec::new();
    };
    docs.iter()
        .filter_map(|doc| {
            let obj = doc.as_object()?;
            let url = obj_text_value(obj, &["url"]);
            if url.is_empty() {
                return None;
            }
            Some(json!({
                "url": url,
                "format": obj_text_value(obj, &["format"]),
                "filename": obj_text_value(obj, &["filename", "fileName", "name"]),
                "type": obj_text_value(obj, &["type", "documentType"]),
                "revision": obj_text_value(obj, &["revision", "rev"]),
            }))
        })
        .collect()
}

fn crumb_text(value: Option<&Value>) -> String {
    match value {
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                if let Some(text) = item.as_str() {
                    text.trim().to_string()
                } else {
                    obj_text(item, &["label", "name", "title", "text", "description"])
                }
            })
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" > "),
        Some(Value::String(text)) => text.trim().to_string(),
        _ => String::new(),
    }
}

fn map_te_feature(feature: &TeFeature, fields: &mut PartFields, flags: &mut MappedFlags) -> bool {
    let name = format!("{} {} {}", feature.name, feature.name_en, feature.group).to_lowercase();
    let value = feature.value.trim();
    if !value.is_empty() {
        if !flags.cavities
            && contains_any(
                &name,
                &[
                    "孔数",
                    "位数",
                    "芯数",
                    "回路数",
                    "position",
                    "positions",
                    "circuit count",
                    "number of circuits",
                    "pin count",
                    "cavities",
                ],
            )
        {
            if let Some(number) = parse_u32(value).filter(|n| *n > 0) {
                fields.cavities = Some(number);
                flags.cavities = true;
                return true;
            }
        }
        if !flags.gender
            && contains_any(
                &name,
                &[
                    "公母",
                    "gender",
                    "连接器类型",
                    "connector type",
                    "contact type",
                    "receptacle type",
                    "plug type",
                ],
            )
        {
            if let Some(gender) = try_normalize_gender(value) {
                fields.gender = gender;
                flags.gender = true;
                return true;
            }
        }
        if !flags.sealing
            && contains_any(
                &name,
                &[
                    "防水",
                    "sealing",
                    "sealable",
                    "ingress protection",
                    "ip rating",
                    "防护等级",
                    "密封等级",
                ],
            )
        {
            let sealing = normalize_te_sealing(value);
            if !sealing.is_empty() {
                fields.sealing = sealing;
                flags.sealing = true;
                return true;
            }
        }
        if !flags.series
            && contains_any(
                &name,
                &[
                    "片宽",
                    "tab width",
                    "tab size",
                    "端子宽度",
                    "contact width",
                    "centerline",
                    "pitch",
                    "间距",
                    "系列",
                    "series",
                    "product family",
                    "产品系列",
                ],
            )
        {
            let series = extract_series(value);
            if !series.is_empty() {
                fields.series = series;
                flags.series = true;
                return true;
            }
        }
        if !flags.wire
            && contains_any(
                &name,
                &[
                    "线径",
                    "wire size",
                    "wire range",
                    "wire gauge",
                    "conductor size",
                    "导线截面积",
                    "适用线径",
                ],
            )
        {
            if let Some((lo, hi)) = parse_wire_range_mm2(value) {
                fields.wire_lo = Some(lo);
                fields.wire_hi = hi;
                flags.wire = true;
                return true;
            }
        }
        if !flags.current
            && contains_any(
                &name,
                &[
                    "额定电流",
                    "rated current",
                    "current rating",
                    "maximum current",
                    "max current",
                ],
            )
        {
            if let Some(ma) = parse_current_ma(value, &feature.unit) {
                fields.rated_current_ma = Some(ma);
                flags.current = true;
                return true;
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------
// 共享映射与输出
// ---------------------------------------------------------------------------

fn map_text(obj: &Map<String, Value>, key: &str) -> String {
    obj.get(key).map(json_text).unwrap_or_default()
}

fn obj_text(value: &Value, keys: &[&str]) -> String {
    value
        .as_object()
        .map(|obj| obj_text_value(obj, keys))
        .unwrap_or_default()
}

fn obj_text_value(obj: &Map<String, Value>, keys: &[&str]) -> String {
    for key in keys {
        if let Some(value) = obj.get(*key) {
            let text = json_text(value);
            if !text.is_empty() {
                return text;
            }
        }
    }
    String::new()
}

fn obj_first_value(obj: &Map<String, Value>, keys: &[&str]) -> String {
    for key in keys {
        if let Some(value) = obj.get(*key) {
            if !value.is_null() {
                let text = json_text(value);
                if !text.is_empty() {
                    return text;
                }
            }
        }
    }
    String::new()
}

fn json_text_or_empty(value: Option<&Value>) -> String {
    value.map(json_text).unwrap_or_default()
}

fn json_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.trim().to_string(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => {
            if *flag {
                "是".to_string()
            } else {
                "否".to_string()
            }
        }
        Value::Array(items) => items
            .iter()
            .map(json_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join("、"),
        Value::Object(_) => serde_json::to_string(value).unwrap_or_default(),
    }
}

fn json_u32(value: &Value) -> Option<u32> {
    match value {
        Value::Number(number) => number.as_u64().and_then(|n| u32::try_from(n).ok()),
        Value::String(text) => parse_u32(text),
        _ => None,
    }
}

fn parse_u32(text: &str) -> Option<u32> {
    let digits: String = text
        .trim()
        .chars()
        .take_while(|ch| ch.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<u32>().ok()
}

fn find_number(text: &str) -> Option<(f64, usize, usize)> {
    let bytes = text.as_bytes();
    let mut start = None;
    for (index, byte) in bytes.iter().enumerate() {
        if byte.is_ascii_digit() || (*byte == b'.' && start.is_some()) {
            if start.is_none() {
                start = Some(index);
            }
        } else if let Some(begin) = start.take() {
            if let Ok(value) = text[begin..index].parse::<f64>() {
                return Some((value, begin, index));
            }
        }
    }
    start.and_then(|begin| {
        text[begin..]
            .parse::<f64>()
            .ok()
            .map(|value| (value, begin, text.len()))
    })
}

fn format_decimal(value: f64) -> String {
    if (value - value.round()).abs() < 1e-9 {
        format!("{value:.0}")
    } else {
        let text = format!("{value:.4}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn clean_series(raw: &str) -> String {
    let text = raw.trim();
    if text.is_empty() {
        return String::new();
    }
    if let Some((value, _, _)) = find_number(text) {
        return format_decimal(value);
    }
    text.trim_end_matches("mm").trim().to_string()
}

fn extract_series(value: &str) -> String {
    let text = value.trim();
    if text.is_empty() {
        return String::new();
    }
    if let Some((number, _, _)) = find_number(text) {
        return format_decimal(number);
    }
    if text.chars().count() <= 32 && !text.contains('：') && !text.contains(':') {
        return text.to_string();
    }
    String::new()
}

fn parse_wire_range_mm2(value: &str) -> Option<(u32, Option<u32>)> {
    let lower = value.to_lowercase();
    if lower.contains("awg") {
        return None;
    }
    let mut numbers = Vec::new();
    let mut rest = lower.as_str();
    while let Some((number, start, end)) = find_number(rest) {
        numbers.push(number);
        if numbers.len() >= 2 {
            break;
        }
        rest = &rest[end.min(rest.len())..];
        let _ = start;
    }
    if numbers.is_empty() {
        return None;
    }
    let convert = |number: f64| -> Option<u32> {
        if !(0.01..=10.0).contains(&number) {
            return None;
        }
        Some((number * 100.0).round() as u32)
    };
    let lo = convert(numbers[0])?;
    let hi = numbers.get(1).and_then(|n| convert(*n));
    Some((lo, hi))
}

fn parse_current_ma(value: &str, unit: &str) -> Option<u32> {
    let (number, _, _) = find_number(value)?;
    let combined = format!("{value} {unit}").to_lowercase();
    if combined.contains("ma") {
        Some(number.round() as u32)
    } else {
        Some((number * 1000.0).round() as u32)
    }
}

fn contains_any(text: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| text.contains(needle))
}

fn try_normalize_gender(raw: &str) -> Option<String> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    let lower = text.to_lowercase();
    if contains_any(&lower, &["无线", "wireless"]) {
        return Some("无线".to_string());
    }
    // female 里含 male：先判母端，避免被当成公端。
    if contains_any(&lower, &["插座", "母", "female", "receptacle", "socket"]) {
        return Some("插座".to_string());
    }
    if contains_any(&lower, &["插头", "公", "male", "plug", "header"]) {
        return Some("插头".to_string());
    }
    None
}

fn normalize_gender(raw: &str) -> String {
    try_normalize_gender(raw).unwrap_or_else(|| raw.trim().to_string())
}

fn normalize_dj_sealing(raw: &str) -> String {
    let text = raw.trim();
    match text {
        "是" | "有" | "yes" | "Yes" | "true" | "1" => "防水".to_string(),
        "否" | "无" | "no" | "No" | "false" | "0" | "" => {
            if text.is_empty() {
                String::new()
            } else {
                "非防水".to_string()
            }
        }
        _ => text.to_string(),
    }
}

fn normalize_te_sealing(raw: &str) -> String {
    let text = raw.trim();
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_lowercase();
    if lower.starts_with("ip") || text.contains("防水") {
        return text.to_string();
    }
    match lower.as_str() {
        "是" | "yes" | "true" | "sealable" | "sealed" => "防水".to_string(),
        "否" | "no" | "false" | "unsealed" | "not sealable" => "非防水".to_string(),
        _ => text.to_string(),
    }
}

fn kind_from_text(text: &str) -> Option<PartKind> {
    let lowered = text.trim().to_lowercase();
    if lowered.is_empty() {
        return None;
    }
    let tokens: Vec<&str> = lowered
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
        .collect();
    let has_token = |wanted: &[&str]| tokens.iter().any(|token| wanted.contains(token));
    if contains_any(&lowered, &["防水栓", "密封圈", "密封塞", "防水塞"])
        || has_token(&["seal", "seals"])
    {
        return Some(PartKind::Seal);
    }
    if contains_any(&lowered, &["盲堵", "堵头", "盲塞"])
        || (has_token(&["plug"]) && contains_any(&lowered, &["cavity", "blind", "dummy"]))
    {
        return Some(PartKind::Plug);
    }
    if contains_any(&lowered, &["端子", "插针", "插孔", "接触件"])
        || has_token(&[
            "terminal",
            "terminals",
            "contact",
            "contacts",
            "tab",
            "tabs",
        ])
    {
        return Some(PartKind::Terminal);
    }
    if contains_any(&lowered, &["护套", "胶壳", "壳体", "外壳"])
        || has_token(&["housing", "housings", "shell"])
    {
        return Some(PartKind::Sheath);
    }
    if contains_any(&lowered, &["连接器"])
        || has_token(&["connector", "connectors", "receptacle", "plug"])
    {
        return Some(PartKind::Sheath);
    }
    Some(PartKind::Other)
}

fn build_name(fields: &PartFields, raw_type: &str) -> String {
    let mut bits: Vec<String> = Vec::new();
    if fields.kind == PartKind::Sheath {
        if let Some(cavities) = fields.cavities {
            bits.push(format!("{cavities} 孔"));
        }
    }
    if !fields.series.is_empty() {
        bits.push(fields.series.clone());
    }
    let label = if raw_type.trim().is_empty() {
        fields.kind.as_str()
    } else {
        raw_type.trim()
    };
    if !label.is_empty() {
        bits.push(label.to_string());
    }
    let mut name = bits.join(" ");
    if !fields.gender.is_empty() {
        name.push_str(&format!("（{}）", fields.gender));
    }
    if name.trim().is_empty() {
        fields.code.clone()
    } else {
        name
    }
}

fn suggested_tool(kind: PartKind) -> &'static str {
    match kind {
        PartKind::Sheath => "plan_save_housing",
        PartKind::Terminal => "plan_save_terminal",
        PartKind::Seal => "plan_save_seal",
        PartKind::Plug => "plan_save_plug",
        PartKind::Other => "plan_save_other_connector_part",
    }
}

fn part_spec_json(fields: &PartFields) -> Value {
    match fields.kind {
        PartKind::Sheath => json!({
            "cavities": fields.cavities,
            "gender": fields.gender,
            "sealing": fields.sealing,
        }),
        PartKind::Terminal => json!({
            "gender": fields.gender,
            "wireMin": fields.wire_lo,
            "wireMax": fields.wire_hi,
            "wireMinMm2": fields.wire_lo.map(|w| w as f64 / 100.0),
            "wireMaxMm2": fields.wire_hi.map(|w| w as f64 / 100.0),
            "ratedCurrentMa": fields.rated_current_ma,
            "fits": fields.fits,
        }),
        PartKind::Seal => json!({
            "wireMin": fields.wire_lo,
            "wireMax": fields.wire_hi,
            "wireMinMm2": fields.wire_lo.map(|w| w as f64 / 100.0),
            "wireMaxMm2": fields.wire_hi.map(|w| w as f64 / 100.0),
            "fits": fields.fits,
        }),
        PartKind::Plug => json!({ "fits": fields.fits }),
        PartKind::Other => json!({}),
    }
}

fn plan_args_json(fields: &PartFields) -> Value {
    let mut args = Map::new();
    args.insert("code".to_string(), json!(fields.code));
    if !fields.group.is_empty() {
        args.insert("group".to_string(), json!(fields.group));
    }
    if !fields.name.is_empty() {
        args.insert("name".to_string(), json!(fields.name));
    }
    if !fields.series.is_empty() {
        args.insert("series".to_string(), json!(fields.series));
    }
    if !fields.remark.is_empty() {
        args.insert("remark".to_string(), json!(fields.remark));
    }
    match fields.kind {
        PartKind::Sheath => {
            if let Some(value) = fields.cavities {
                args.insert("cavities".to_string(), json!(value));
            }
            if !fields.gender.is_empty() {
                args.insert("gender".to_string(), json!(fields.gender));
            }
            if !fields.sealing.is_empty() {
                args.insert("sealing".to_string(), json!(fields.sealing));
            }
        }
        PartKind::Terminal => {
            if !fields.gender.is_empty() {
                args.insert("gender".to_string(), json!(fields.gender));
            }
            if let Some(value) = fields.wire_lo {
                args.insert("wireMin".to_string(), json!(value));
            }
            if let Some(value) = fields.wire_hi {
                args.insert("wireMax".to_string(), json!(value));
            }
            if let Some(value) = fields.rated_current_ma {
                args.insert("ratedCurrentMa".to_string(), json!(value));
            }
        }
        PartKind::Seal => {
            if let Some(value) = fields.wire_lo {
                args.insert("wireMin".to_string(), json!(value));
            }
            if let Some(value) = fields.wire_hi {
                args.insert("wireMax".to_string(), json!(value));
            }
        }
        PartKind::Plug | PartKind::Other => {}
    }
    Value::Object(args)
}

fn candidate_json(fields: &PartFields, extra: Value) -> Value {
    let part = ConnectorPart::from_fields(fields.clone());
    let issues: Vec<String> = validate_part(&part).err().into_iter().collect();
    let mut obj = Map::new();
    obj.insert("code".to_string(), json!(fields.code));
    obj.insert("name".to_string(), json!(fields.name));
    obj.insert("kind".to_string(), json!(fields.kind.as_str()));
    obj.insert("group".to_string(), json!(fields.group));
    obj.insert("series".to_string(), json!(fields.series));
    obj.insert("spec".to_string(), part_spec_json(fields));
    obj.insert("remark".to_string(), json!(fields.remark));
    obj.insert("issues".to_string(), json!(issues));
    obj.insert(
        "suggestedTool".to_string(),
        json!(suggested_tool(fields.kind)),
    );
    obj.insert("planArgs".to_string(), plan_args_json(fields));
    if let Some(extra_obj) = extra.as_object() {
        for (key, value) in extra_obj {
            obj.insert(key.clone(), value.clone());
        }
    }
    Value::Object(obj)
}

#[cfg(test)]
#[path = "connector_online_tests.rs"]
mod tests;
