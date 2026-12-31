pub const STRENGTH_ORDER: [&str; 4] = ["weak", "fair", "strong", "elite"];

pub const COMMON_PATTERNS: [&str; 16] = [
    "password", "123456", "qwerty", "letmein", "admin", "welcome", "iloveyou", "abc123", "111111",
    "dragon", "monkey", "sunshine", "princess", "football", "master", "changeme",
];

fn has_repeat_run(chars: &[char], run: usize) -> bool {
    if chars.len() < run {
        return false;
    }
    let mut streak = 1usize;
    for i in 1..chars.len() {
        if chars[i] == chars[i - 1] {
            streak += 1;
            if streak >= run {
                return true;
            }
        } else {
            streak = 1;
        }
    }
    false
}

pub fn score(pw: &str) -> u32 {
    if pw.is_empty() {
        return 0;
    }
    let chars: Vec<char> = pw.chars().collect();
    let l = chars.len() as i32;
    let mut sc: i32 = l.min(16) * 3;
    let has_lower = chars.iter().any(|c| c.is_ascii_lowercase());
    let has_upper = chars.iter().any(|c| c.is_ascii_uppercase());
    let has_digit = chars.iter().any(|c| c.is_ascii_digit());
    let has_symbol = chars.iter().any(|c| !c.is_ascii_alphanumeric());
    let classes = [has_lower, has_upper, has_digit, has_symbol].iter().filter(|b| **b).count() as i32;
    sc += classes * 8;
    let mut set = std::collections::HashSet::new();
    for c in &chars {
        set.insert(*c);
    }
    let uniq = set.len() as f32 / l.max(1) as f32;
    sc += (uniq * 20.0) as i32;
    let low = pw.to_ascii_lowercase();
    if COMMON_PATTERNS.iter().any(|p| low.contains(p)) {
        sc -= 25;
    }
    if has_repeat_run(&chars, 4) {
        sc -= 10;
    }
    if low.contains("0123") || low.contains("1234") || low.contains("2345") || low.contains("abcd") || low.contains("qwer") {
        sc -= 10;
    }
    if l < 8 {
        sc -= 20;
    }
    if l >= 20 {
        sc += 6;
    }
    sc.clamp(0, 100) as u32
}

pub fn bucket_index(score: u32) -> usize {
    if score < 30 {
        0
    } else if score < 55 {
        1
    } else if score < 78 {
        2
    } else {
        3
    }
}

pub fn bucket_name(score: u32) -> &'static str {
    STRENGTH_ORDER[bucket_index(score)]
}
