pub const EMAIL_VARIANT_DOMAINS: [&str; 16] = [
    "gmail.com",
    "outlook.com",
    "hotmail.com",
    "yahoo.com",
    "icloud.com",
    "aol.com",
    "proton.me",
    "protonmail.com",
    "live.com",
    "msn.com",
    "gmx.com",
    "mail.com",
    "zoho.com",
    "yandex.com",
    "fastmail.com",
    "hey.com",
];

pub const FREEMAIL_ALIASES: [(&str, &str); 4] = [
    ("googlemail.com", "gmail.com"),
    ("pm.me", "proton.me"),
    ("ymail.com", "yahoo.com"),
    ("hotmail.co.uk", "hotmail.com"),
];

/// gmail dots, +tags, provider aliases -> canonical login.
pub fn fold_login(login: &str) -> String {
    let u = login.trim().to_ascii_lowercase();
    let (local, dom) = match u.rsplit_once('@') {
        Some((l, d)) => (l.to_string(), d.to_string()),
        None => return u,
    };
    let dom = FREEMAIL_ALIASES
        .iter()
        .find(|(a, _)| *a == dom)
        .map(|(_, b)| b.to_string())
        .unwrap_or(dom);
    let local = local.split('+').next().unwrap_or("").to_string();
    let local = if dom == "gmail.com" { local.replace('.', "") } else { local };
    format!("{local}@{dom}")
}
