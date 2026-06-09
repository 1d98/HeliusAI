use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DetectedMetadata {
    pub quantization: Option<String>,
    pub family: Option<String>,
    pub chat_template: Option<String>,
    pub is_instruct: bool,
    pub has_tools: bool,
    pub is_vision: bool,
}

pub fn detect(repo: &str, file_name: &str, has_mmproj: bool) -> DetectedMetadata {
    let mut meta = DetectedMetadata::default();

    let quant_re = regex::Regex::new(r"(?i)\b(Q[2-8]_(K_[SML]|_[01])|IQ[1-4]_[A-Z]+)\b").unwrap();
    if let Some(cap) = quant_re.captures(file_name) {
        meta.quantization = Some(cap[1].to_uppercase());
    }

    let family_re = regex::Regex::new(
        r"(?i)\b(qwen-?\d+(?:\.\d+)?|llama-?\d+(?:\.\d+)?|gemma-?\d+(?:\.\d+)?|mistral-?\d+(?:\.\d+)?|phi-?\d+(?:\.\d+)?|deepseek-?\d+(?:\.\d+)?|mixtral-?\d+(?:\.\d+)?)\b",
    )
    .unwrap();
    if let Some(cap) = family_re.captures(file_name) {
        meta.family = Some(cap[1].replace('-', "").to_lowercase());
    }
    if meta.family.is_none() {
        if let Some(part) = repo.split('/').nth(1) {
            let family_re2 = regex::Regex::new(r"(?i)^([a-z]+)\d*(?:\.\d+)?").unwrap();
            if let Some(cap) = family_re2.captures(part) {
                meta.family = Some(cap[1].to_lowercase());
            }
        }
    }

    let lower = file_name.to_lowercase();
    meta.is_instruct = lower.contains("instruct")
        || lower.contains("-it-")
        || lower.ends_with("-it")
        || lower.contains("-chat-")
        || lower.ends_with("-chat");
    if lower.contains("chatml") {
        meta.chat_template = Some("chatml".to_string());
    } else if lower.contains("llama-3") || lower.contains("llama3") {
        meta.chat_template = Some("llama3".to_string());
    } else if lower.contains("llama-2") || lower.contains("llama2") {
        meta.chat_template = Some("llama2".to_string());
    } else if lower.contains("mistral") {
        meta.chat_template = Some("mistral".to_string());
    } else if lower.contains("gemma") {
        meta.chat_template = Some("gemma".to_string());
    } else if lower.contains("qwen") {
        meta.chat_template = Some("chatml".to_string());
    }

    meta.has_tools =
        lower.contains("tool") || lower.contains("instruct") || lower.contains("function");

    meta.is_vision =
        (lower.contains("vl") || lower.contains("vision") || lower.contains("llava")) && has_mmproj;

    meta
}

pub fn pretty_display_name(file_name: &str, _family: Option<&str>, quant: Option<&str>) -> String {
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);

    let (base_stem, quant_suffix) = match quant {
        Some(q) => {
            let q_lower = q.to_lowercase();
            let stem_lower = stem.to_lowercase();
            if let Some(idx) = stem_lower.rfind(&format!("-{q_lower}")) {
                (&stem[..idx], Some(q))
            } else {
                (stem, None)
            }
        }
        None => (stem, None),
    };

    let mut tokens: Vec<String> = Vec::new();
    let split_re = regex::Regex::new(r"[^A-Za-z0-9.]+").unwrap();
    let alpha_num_re = regex::Regex::new(r"^([A-Za-z]+)(.*)$").unwrap();
    for raw in base_stem.split('-') {
        if raw.is_empty() {
            continue;
        }
        let pieces: Vec<String> = split_re
            .split(raw)
            .filter(|p| !p.is_empty())
            .map(|p| p.to_string())
            .collect();
        for piece in pieces {
            if let Some(cap) = alpha_num_re.captures(&piece) {
                let prefix = &cap[1];
                let rest = &cap[2];
                if !prefix.is_empty() {
                    tokens.push(format_token(prefix));
                }
                if !rest.is_empty() {
                    let dot_split: Vec<&str> = rest.split('.').collect();
                    let all_num = dot_split
                        .iter()
                        .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
                    if all_num && dot_split.len() > 1 {
                        tokens.push(format_token(&dot_split.join(".")));
                    } else {
                        for s in dot_split {
                            if !s.is_empty() {
                                tokens.push(format_token(s));
                            }
                        }
                    }
                }
            } else {
                tokens.push(format_token(&piece));
            }
        }
    }

    let pretty = tokens.join(" ");
    match quant_suffix {
        Some(q) => {
            let q_pretty = q.replace('_', " ");
            format!("{pretty} ({q_pretty})")
        }
        None => pretty,
    }
}

fn format_token(s: &str) -> String {
    let upper = s.to_uppercase();
    match upper.as_str() {
        "IT" => return "IT".to_string(),
        "CHAT" | "INSTRUCT" => {
            let mut c = s.chars();
            let first = c.next().unwrap().to_uppercase().to_string();
            return first + c.as_str();
        }
        "BASE" => return "Base".to_string(),
        _ if s.chars().all(|c| c.is_ascii_digit()) => return s.to_string(),
        _ if s.len() <= 3
            && s.chars().all(|c| {
                c.is_ascii_digit()
                    || c == 'B'
                    || c == 'K'
                    || c == 'M'
                    || c == 'b'
                    || c == 'k'
                    || c == 'm'
            }) =>
        {
            return upper;
        }
        _ => {}
    }
    let mut c = s.chars();
    let first = c.next().unwrap().to_uppercase().to_string();
    first + c.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_qwen2_5_quant() {
        let m = detect(
            "Qwen/Qwen2.5-7B-Instruct-GGUF",
            "qwen2.5-7b-instruct-q5_k_m.gguf",
            false,
        );
        assert_eq!(m.quantization.as_deref(), Some("Q5_K_M"));
        assert_eq!(m.family.as_deref(), Some("qwen2.5"));
        assert!(m.is_instruct);
        assert!(m.has_tools);
    }

    #[test]
    fn detect_gemma3() {
        let m = detect(
            "google/gemma-3-1b-it-GGUF",
            "gemma-3-1b-it-q4_k_m.gguf",
            false,
        );
        assert_eq!(m.family.as_deref(), Some("gemma3"));
        assert_eq!(m.quantization.as_deref(), Some("Q4_K_M"));
        assert!(m.is_instruct);
    }

    #[test]
    fn detect_llama3_1() {
        let m = detect(
            "meta-llama/Llama-3.1-8B-Instruct-GGUF",
            "llama-3.1-8b-instruct-q4_k_s.gguf",
            false,
        );
        assert_eq!(m.family.as_deref(), Some("llama3.1"));
        assert_eq!(m.quantization.as_deref(), Some("Q4_K_S"));
    }

    #[test]
    fn detect_vision_with_mmproj() {
        let m = detect("xtuner/llava-1.6-gguf", "llava-v1.6-13b-q4_k_m.gguf", true);
        assert!(m.is_vision);
    }

    #[test]
    fn detect_vision_without_mmproj() {
        let m = detect("xtuner/llava-1.6-gguf", "llava-v1.6-13b-q4_k_m.gguf", false);
        assert!(!m.is_vision);
    }

    #[test]
    fn detect_iq_quant() {
        let m = detect("org/repo", "model-iq2_xs.gguf", false);
        assert_eq!(m.quantization.as_deref(), Some("IQ2_XS"));
    }

    #[test]
    fn detect_fallback_from_repo() {
        let m = detect("somebody/somemodel-9B-GGUF", "model-q8_0.gguf", false);
        assert_eq!(m.family.as_deref(), Some("somemodel"));
    }

    #[test]
    fn detect_tools_via_function() {
        let m = detect("o/r", "model-function-calling-q4.gguf", false);
        assert!(m.has_tools);
    }

    #[test]
    fn pretty_name_gemma3() {
        let p = pretty_display_name("gemma-3-1b-it-q4_k_m.gguf", Some("gemma3"), Some("Q4_K_M"));
        assert_eq!(p, "Gemma 3 1B IT (Q4 K M)");
    }

    #[test]
    fn pretty_name_qwen() {
        let p = pretty_display_name(
            "qwen2.5-7b-instruct-q5_k_m.gguf",
            Some("qwen2.5"),
            Some("Q5_K_M"),
        );
        assert_eq!(p, "Qwen 2.5 7B Instruct (Q5 K M)");
    }

    #[test]
    fn pretty_name_no_quant() {
        let p = pretty_display_name("model-name.gguf", Some("llama3"), None);
        assert_eq!(p, "Model Name");
    }
}
