use crate::fold::EMAIL_VARIANT_DOMAINS;
use crate::strength;
use crate::unicode::clean;
use cf_core::config::PipelineOptions;
use cf_core::model::Credential;
use cf_core::{CfError, Result};
use regex::Regex;

pub const JUNK_USERS: [&str; 34] = [
    "profile", "profiles", "browser", "application", "app", "name", "value", "url", "uri", "login",
    "username", "user", "password", "pass", "passwd", "pwd", "email", "mail", "host", "port", "type",
    "version", "status", "note", "comment", "path", "file", "software", "client", "os", "platform",
    "account", "domain", "server",
];

pub const JUNK_VALUES: [&str; 20] = [
    "default", "chrome", "edge", "firefox", "safari", "opera", "none", "null", "true", "false",
    "yes", "no", "unknown", "n/a", "na", "windows", "android", "linux", "mac", "ios",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    Empty,
    Noise,
    RegexExcluded,
    RegexNotIncluded,
    NoCredential,
    DomainBlocked,
    DomainNotAllowed,
    SourceBlocked,
    SourceNotAllowed,
    PasswordPolicy,
    TooWeak,
    TooStrong,
}

#[derive(Debug, Clone)]
pub struct LineOutcome {
    pub credential: Option<Credential>,
    pub strength: u32,
    pub source_host: Option<String>,
    pub urls_stripped: u32,
    pub prefix_stripped: bool,
    pub reject: Option<RejectReason>,
}

impl LineOutcome {
    fn rejected(reason: RejectReason) -> Self {
        Self {
            credential: None,
            strength: 0,
            source_host: None,
            urls_stripped: 0,
            prefix_stripped: false,
            reject: Some(reason),
        }
    }
}

const RE_EMAIL: &str = r"^[^@\s]+@(?:[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?\.)+[A-Za-z]{2,63}$";
const RE_BARE: &str = r"^[^\s@:]+$";
const RE_SCHEME: &str = r"^[A-Za-z][A-Za-z0-9+.\-]*://";
const RE_OS_NOISE: &str = r"(?i)^(?:windows|android|linux|mac|macos|ios|unix|ubuntu|chrome|edge|firefox|file|about|javascript|data|mailto|blob)\s*://";
const RE_HOST_SEG: &str = r"^(?:localhost|(?:\d{1,3}\.){3}\d{1,3}|(?:[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?\.)+[A-Za-z]{2,63})$";
const RE_HOST_TAIL: &str = r"(?i)^(?:localhost|(?:\d{1,3}\.){3}\d{1,3}|(?:[A-Za-z0-9-]+\.)+[A-Za-z]{2,63})(?::\d{1,5})?(?:/\S*)?$";
const RE_HOST_PICK: &str = r"(?i)([A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?(?:\.[A-Za-z0-9](?:[A-Za-z0-9-]*[A-Za-z0-9])?)*\.[A-Za-z]{2,63})";

/// "auto" | "colon" | "pipe" | "tab" | "semicolon" | "comma" | single char
pub fn parse_delim(s: &str) -> Option<char> {
    match s.trim().to_ascii_lowercase().as_str() {
        "auto" | "" => None,
        "colon" | ":" => Some(':'),
        "pipe" | "|" => Some('|'),
        "tab" | "\\t" | "\t" => Some('\t'),
        "semicolon" | ";" => Some(';'),
        "comma" | "," => Some(','),
        other => other.chars().next().filter(|c| !c.is_ascii_alphanumeric() && !c.is_whitespace()),
    }
}

pub fn detect_delimiter(sample: &[String]) -> char {
    let mut tab = 0i32;
    let mut pipe = 0i32;
    let mut semi = 0i32;
    let mut comma = 0i32;
    let mut colon = 0i32;
    for ln in sample {
        if ln.trim().is_empty() {
            continue;
        }
        if ln.contains('\t') {
            tab += 2;
        }
        if ln.contains('|') {
            pipe += 2;
        }
        if ln.contains(';') {
            semi += 1;
        }
        if ln.contains(',') {
            comma += 1;
        }
        if ln.contains(':') {
            colon += 1;
        }
    }
    if pipe > colon && pipe >= tab && pipe >= semi && pipe >= comma {
        return '|';
    }
    if tab > colon {
        return '\t';
    }
    if semi > colon && semi >= comma {
        return ';';
    }
    if comma > colon {
        return ',';
    }
    ':'
}

fn strip_ws_around_colon(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == ':' {
            while out.ends_with(' ') || out.ends_with('\t') {
                out.pop();
            }
            out.push(':');
            let mut j = i + 1;
            while j < chars.len() && (chars[j] == ' ' || chars[j] == '\t') {
                j += 1;
            }
            i = j;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

pub fn normalize_line(s: &str, delim: char) -> String {
    let mut out = s.replace('\u{0000}', "");
    if delim != ':' {
        out = out.replacen(delim, ":", 4);
    }
    out = out.replace('\t', ":").replace('|', ":").replace(';', ":");
    strip_ws_around_colon(&out)
}

pub fn host_allowed(host: &str, tokens: &[String]) -> bool {
    let h = host.to_ascii_lowercase();
    if h.is_empty() {
        return false;
    }
    tokens.iter().any(|t| h == *t || h.ends_with(&format!(".{t}")) || h.contains(t.as_str()))
}

fn has_alnum(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_alphanumeric())
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 {
        let b = t.as_bytes();
        if (b[0] == b'"' && b[b.len() - 1] == b'"') || (b[0] == b'\'' && b[b.len() - 1] == b'\'') {
            return t[1..t.len() - 1].to_string();
        }
    }
    t.to_string()
}

fn validate(user: &str, pw: &str) -> Option<(String, String)> {
    let u = unquote(user);
    let p = unquote(pw);
    if u.is_empty() || p.is_empty() {
        return None;
    }
    if u.len() > 254 || p.len() > 512 {
        return None;
    }
    if u.contains(' ') || u.contains('\t') {
        return None;
    }
    if u.contains("://") {
        return None;
    }
    if u.contains(':') {
        return None;
    }
    if !has_alnum(&u) {
        return None;
    }
    let ul = u.to_ascii_lowercase();
    let pl = p.to_ascii_lowercase();
    if JUNK_USERS.contains(&ul.as_str()) && JUNK_VALUES.contains(&pl.as_str()) {
        return None;
    }
    Some((u, p))
}

pub fn strip_website_prefix(line: &str) -> String {
    let s = line.trim();
    let re = Regex::new(
        r"(?i)^(?:https?://|ftp://)?(?:www\.)?(?:[A-Za-z0-9\-]+\.)+[A-Za-z]{2,63}(?::\d+)?(?:/[^\s:]*)?\s*[:|;]\s*(\S.*)$",
    );
    if let Ok(re) = re {
        if let Some(c) = re.captures(s) {
            if let Some(rest) = c.get(1) {
                let rest = rest.as_str();
                if rest.contains(':') || rest.contains('|') || rest.contains(';') {
                    return rest.to_string();
                }
            }
        }
    }
    line.to_string()
}

pub struct Parser {
    pub opts: PipelineOptions,
    email_re: Regex,
    bare_re: Regex,
    scheme_re: Regex,
    os_noise_re: Regex,
    host_seg_re: Regex,
    host_tail_re: Regex,
    host_pick_re: Regex,
    include_re: Option<Regex>,
    exclude_re: Option<Regex>,
    custom_re: Option<Regex>,
    pub delimiter: char,
    pub email_variants: bool,
    pub email_variants_all: bool,
}

impl Parser {
    pub fn new(opts: PipelineOptions) -> Result<Parser> {
        let comp = |pat: &str, label: &str| -> Result<Regex> {
            Regex::new(pat).map_err(|e| CfError::Parse(format!("{label}: {e}")))
        };
        let include_re = match &opts.include_re {
            Some(p) if !p.trim().is_empty() => Some(comp(p, "pipeline.include_re")?),
            _ => None,
        };
        let exclude_re = match &opts.exclude_re {
            Some(p) if !p.trim().is_empty() => Some(comp(p, "pipeline.exclude_re")?),
            _ => None,
        };
        let custom_re = match &opts.custom_regex {
            Some(p) if !p.trim().is_empty() => Some(comp(p, "pipeline.custom_regex")?),
            _ => None,
        };
        Ok(Parser {
            email_re: comp(RE_EMAIL, "email")?,
            bare_re: comp(RE_BARE, "bare")?,
            scheme_re: comp(RE_SCHEME, "scheme")?,
            os_noise_re: comp(RE_OS_NOISE, "os-noise")?,
            host_seg_re: comp(RE_HOST_SEG, "host-seg")?,
            host_tail_re: comp(RE_HOST_TAIL, "host-tail")?,
            host_pick_re: comp(RE_HOST_PICK, "host-pick")?,
            include_re,
            exclude_re,
            custom_re,
            delimiter: parse_delim(&opts.delimiter).unwrap_or(':'),
            email_variants: opts.email_variants,
            email_variants_all: opts.email_variants_all,
            opts,
        })
    }

    pub fn parse_line(&self, raw: &str) -> LineOutcome {
        self.parse_line_with_delim(raw, self.delimiter)
    }

    pub fn parse_line_with_delim(&self, raw: &str, delim: char) -> LineOutcome {
        let cleaned = clean(raw);
        let s0 = cleaned.trim();
        if s0.is_empty() {
            return LineOutcome::rejected(RejectReason::Empty);
        }
        if let Some(re) = &self.exclude_re {
            if re.is_match(s0) {
                return LineOutcome::rejected(RejectReason::RegexExcluded);
            }
        }
        if let Some(re) = &self.include_re {
            if !re.is_match(s0) {
                return LineOutcome::rejected(RejectReason::RegexNotIncluded);
            }
        }
        if self.opts.filter_noise && !self.opts.noise_keywords.is_empty() {
            let low = s0.to_ascii_lowercase();
            if self.opts.noise_keywords.iter().any(|k| !k.is_empty() && low.contains(k.as_str())) {
                return LineOutcome::rejected(RejectReason::Noise);
            }
        }
        let host = self.source_host(s0);
        if let Some(h) = &host {
            if !self.opts.allow_source.is_empty() && !host_allowed(h, &self.opts.allow_source) {
                return LineOutcome::rejected(RejectReason::SourceNotAllowed);
            }
            if !self.opts.block_source.is_empty() && host_allowed(h, &self.opts.block_source) {
                return LineOutcome::rejected(RejectReason::SourceBlocked);
            }
        } else if !self.opts.allow_source.is_empty() {
            return LineOutcome::rejected(RejectReason::SourceNotAllowed);
        }

        let mut out = LineOutcome {
            credential: None,
            strength: 0,
            source_host: host,
            urls_stripped: 0,
            prefix_stripped: false,
            reject: None,
        };

        let mut s = s0.to_string();
        if self.opts.strip_url_prefix {
            let s2 = strip_website_prefix(&s);
            if s2 != s {
                out.prefix_stripped = true;
                s = s2;
            }
        }

        let pair: Option<(String, String)> = if let Some(re) = &self.custom_re {
            match apply_custom_regex(re, &s) {
                Some(p) => Some(p),
                None => return with_reject(out, RejectReason::NoCredential),
            }
        } else {
            let norm = normalize_line(&s, delim);
            let (pair, urls) = self.extract_tokens(&norm);
            out.urls_stripped = urls;
            pair
        };

        let (user, pw) = match pair {
            Some(p) => p,
            None => return with_reject(out, RejectReason::NoCredential),
        };
        let (user, pw) = match validate(&user, &pw) {
            Some(p) => p,
            None => return with_reject(out, RejectReason::NoCredential),
        };

        let domain = user
            .rsplit_once('@')
            .map(|(_, d)| d.to_ascii_lowercase())
            .unwrap_or_default();
        if !self.opts.filter_domains.is_empty()
            && self
                .opts
                .filter_domains
                .iter()
                .any(|d| domain == *d || domain.ends_with(&format!(".{d}")))
        {
            return with_reject(out, RejectReason::DomainBlocked);
        }
        if !self.opts.allow_domains.is_empty()
            && !self
                .opts
                .allow_domains
                .iter()
                .any(|d| domain == *d || domain.ends_with(&format!(".{d}")))
        {
            return with_reject(out, RejectReason::DomainNotAllowed);
        }

        let pw_len = pw.chars().count();
        if pw_len < self.opts.min_pw_len {
            return with_reject(out, RejectReason::PasswordPolicy);
        }
        if let Some(mx) = self.opts.max_pw_len {
            if pw_len > mx {
                return with_reject(out, RejectReason::PasswordPolicy);
            }
        }
        if self.opts.require_digit && !pw.chars().any(|c| c.is_ascii_digit()) {
            return with_reject(out, RejectReason::PasswordPolicy);
        }
        if self.opts.require_upper && !pw.chars().any(|c| c.is_ascii_uppercase()) {
            return with_reject(out, RejectReason::PasswordPolicy);
        }
        if self.opts.require_symbol && !pw.chars().any(|c| !c.is_ascii_alphanumeric()) {
            return with_reject(out, RejectReason::PasswordPolicy);
        }
        let sc = strength::score(&pw);
        if let Some(min) = self.opts.min_strength {
            if sc < min {
                return with_reject(out, RejectReason::TooWeak);
            }
        }
        if let Some(max) = self.opts.max_strength {
            if sc > max {
                return with_reject(out, RejectReason::TooStrong);
            }
        }
        out.strength = sc;
        out.credential = Some(Credential { login: user, password: pw });
        out
    }

    fn looks_like_host(&self, seg: &str) -> bool {
        !seg.is_empty() && !seg.contains('@') && self.host_seg_re.is_match(seg)
    }

    fn clean_scheme_token(&self, tok: &str) -> String {
        let body = self.scheme_re.replace(tok, "").to_string();
        // A) scheme://user:pass@host[:port][/path]
        if let Some(at) = body.rfind('@') {
            if at > 0 {
                let head = &body[..at];
                let host_part = &body[at + 1..];
                if self.host_tail_re.is_match(host_part) && head.contains(':') {
                    if let Some((u, p)) = head.split_once(':') {
                        return format!("{u}:{p}");
                    }
                }
            }
        }
        // B) scheme://host[:port][/path][:|;]user:pass
        let had_slash = body.contains('/');
        let tail = if had_slash {
            body.rsplit('/').next().unwrap_or("").to_string()
        } else {
            body.clone()
        };
        if tail.is_empty() {
            return String::new();
        }
        let segs: Vec<&str> = tail.split(':').collect();
        let mut drop = 0usize;
        if !had_slash && !segs.is_empty() && self.looks_like_host(segs[0]) {
            drop = 1;
            if segs.len() >= 4 && !segs[1].is_empty() && segs[1].chars().all(|c| c.is_ascii_digit()) {
                drop = 2;
            }
        } else if had_slash && segs.len() >= 3 && !segs[0].contains('@') {
            drop = 1;
        }
        if segs.len() <= drop + 1 {
            return String::new();
        }
        segs[drop..].join(":")
    }

    /// returns (usable_token, was_url)
    fn clean_token(&self, tok: &str) -> (String, bool) {
        if tok.is_empty() {
            return (String::new(), false);
        }
        if self.scheme_re.is_match(tok) {
            if self.os_noise_re.is_match(tok) {
                return (String::new(), true);
            }
            return (self.clean_scheme_token(tok), true);
        }
        let low = tok.to_ascii_lowercase();
        if low.starts_with("www.") {
            // www.host/path...:cred  |  www.host:cred
            if let Some((_, rest)) = tok.split_once('/') {
                let last = rest.rsplit('/').next().unwrap_or("");
                if !last.contains(':') {
                    return (String::new(), true);
                }
                if rest.contains('/') {
                    return (last.to_string(), true);
                }
                let segs: Vec<&str> = last.split(':').collect();
                if segs.len() >= 3 && !segs[0].contains('@') {
                    return (segs[1..].join(":"), true);
                }
                return (last.to_string(), true);
            }
            let parts: Vec<&str> = tok.split(':').collect();
            if parts.len() >= 3 {
                return (parts[1..].join(":"), true);
            }
            return (String::new(), true);
        }
        (tok.to_string(), false)
    }

    fn extract_tokens(&self, line: &str) -> (Option<(String, String)>, u32) {
        let mut urls = 0u32;
        let mut kept: Vec<String> = Vec::new();
        for tok in line.split_whitespace() {
            let (nt, hit) = self.clean_token(tok);
            if hit {
                urls += 1;
            }
            if !nt.is_empty() {
                kept.push(nt);
            }
        }
        let mut cand: Option<&String> = None;
        for t in &kept {
            if t.contains(':') {
                cand = Some(t);
            }
        }
        if let Some(c) = cand {
            if let Some((u, p)) = c.split_once(':') {
                return (Some((u.to_string(), p.to_string())), urls);
            }
        }
        if self.opts.allow_space_pairs
            && kept.len() == 2
            && !kept[0].contains(':')
            && (kept[0].contains('@') || kept[0].contains('.'))
            && !kept[1].contains('@')
        {
            return (Some((kept[0].clone(), kept[1].clone())), urls);
        }
        (None, urls)
    }

    pub fn source_host(&self, line: &str) -> Option<String> {
        for tok in line.split_whitespace() {
            if self.os_noise_re.is_match(tok) {
                continue;
            }
            let low = tok.to_ascii_lowercase();
            if low.starts_with("www.") {
                let host = low.split(['/', ':']).next().unwrap_or("");
                let host = host.trim_start_matches("www.");
                if host.contains('.') {
                    return Some(host.to_string());
                }
            }
            if let Some((_, rest)) = tok.split_once("://") {
                let authority = rest.split('/').next().unwrap_or("");
                let hostport = authority.rsplit('@').next().unwrap_or("");
                let host = hostport.split(':').next().unwrap_or("");
                let h = host.to_ascii_lowercase();
                if h.contains('.') {
                    return Some(h);
                }
                continue;
            }
            if tok.contains('@') {
                continue;
            }
            if let Some(c) = self.host_pick_re.captures(tok) {
                if let Some(m) = c.get(1) {
                    let h = m.as_str().to_ascii_lowercase();
                    if h.contains('.') {
                        return Some(h);
                    }
                }
            }
        }
        None
    }

    pub fn is_email(&self, s: &str) -> bool {
        self.email_re.is_match(s)
    }

    pub fn is_bare(&self, s: &str) -> bool {
        self.bare_re.is_match(s)
    }

    /// email-variant expansion for one credential
    ///
    /// - `email_variants`: bare `username:password` logins are expanded to one
    ///   line per common email domain.
    /// - `email_variants_all`: every credential is expanded to one line per
    ///   common email domain using the local part of the login; existing email
    ///   logins are expanded by replacing their domain, and the original line is
    ///   kept when its domain is not one of the common domains.
    pub fn expand_entries(&self, cred: &Credential) -> Vec<String> {
        if self.email_variants_all {
            return expand_all_domains(cred);
        }
        if self.email_variants && self.bare_re.is_match(&cred.login) && !cred.login.contains('@') {
            EMAIL_VARIANT_DOMAINS
                .iter()
                .map(|d| format!("{}@{}:{}", cred.login, d, cred.password))
                .collect()
        } else {
            vec![cred.line()]
        }
    }

    pub fn explain(&self, line: &str) -> String {
        let mut out = String::new();
        out.push_str(&format!("RAW          : {line:?}\n"));
        let s = clean(line);
        out.push_str(&format!("CLEANED      : {:?}\n", s.trim()));
        let delim = self.delimiter;
        out.push_str(&format!("DELIMITER    : {:?}\n", delim));
        let normalized = normalize_line(s.trim(), delim);
        out.push_str(&format!("NORMALIZED   : {normalized:?}\n"));
        out.push_str(&format!(
            "SOURCE HOST  : {}\n",
            self.source_host(s.trim()).unwrap_or_else(|| "(none)".into())
        ));
        let (pair, urls) = self.extract_tokens(&normalized);
        out.push_str(&format!("TOKENS       : {pair:?}   (urls removed: {urls})\n"));
        let outcome = self.parse_line_with_delim(line, delim);
        match outcome.credential {
            None => {
                out.push_str(&format!("RESULT       : REJECTED ({:?})\n", outcome.reject));
            }
            Some(c) => {
                out.push_str(&format!("LOGIN        : {}\n", c.login));
                out.push_str(&format!("PASSWORD     : {}\n", c.password));
                out.push_str(&format!(
                    "PASSWORD LEN : {}   STRENGTH: {}/100 ({})\n",
                    c.password.chars().count(),
                    outcome.strength,
                    strength::bucket_name(outcome.strength)
                ));
                out.push_str(&format!("FOLDED KEY   : {}\n", crate::fold::fold_login(&c.login)));
                out.push_str(&format!("FINAL LINE   : {}\n", c.line()));
                if self.email_variants_all {
                    out.push_str(&format!(
                        "NOTE         : email expansion (all lines) gives {} lines\n",
                        expand_all_domains(&c).len()
                    ));
                } else if self.email_variants && self.is_bare(&c.login) {
                    out.push_str(&format!(
                        "NOTE         : bare username -> email expansion gives {} lines\n",
                        EMAIL_VARIANT_DOMAINS.len()
                    ));
                }
            }
        }
        out
    }
}

fn expand_all_domains(cred: &Credential) -> Vec<String> {
    let login = cred.login.trim();
    let (local, existing_domain) = match login.rsplit_once('@') {
        Some((l, d)) => (l, Some(d.to_ascii_lowercase())),
        None => (login, None),
    };
    let existing_is_common = existing_domain
        .as_deref()
        .map(|d| EMAIL_VARIANT_DOMAINS.iter().any(|c| *c == d))
        .unwrap_or(false);
    let mut out = Vec::with_capacity(EMAIL_VARIANT_DOMAINS.len() + 1);
    if existing_domain.is_some() && !existing_is_common {
        out.push(cred.line());
    }
    for d in EMAIL_VARIANT_DOMAINS {
        out.push(format!("{local}@{d}:{}", cred.password));
    }
    out
}

fn with_reject(mut o: LineOutcome, r: RejectReason) -> LineOutcome {
    o.reject = Some(r);
    o.credential = None;
    o
}

fn apply_custom_regex(re: &Regex, line: &str) -> Option<(String, String)> {
    let caps = re.captures(line)?;
    let names = re.capture_names().flatten().collect::<Vec<_>>();
    let mut user: Option<&str> = None;
    let mut pass: Option<&str> = None;
    for n in names {
        match n.to_ascii_lowercase().as_str() {
            "user" | "login" | "email" | "u" => user = caps.name(n).map(|m| m.as_str()),
            "pass" | "password" | "pwd" | "pw" | "p" => pass = caps.name(n).map(|m| m.as_str()),
            _ => {}
        }
    }
    if user.is_none() || pass.is_none() {
        if caps.len() >= 3 {
            user = caps.get(1).map(|m| m.as_str());
            pass = caps.get(2).map(|m| m.as_str());
        }
    }
    Some((user?.to_string(), pass?.to_string()))
}

pub fn looks_textual(head: &[u8]) -> bool {
    if head.is_empty() {
        return true;
    }
    if head.contains(&0) {
        return false;
    }
    let printable = head
        .iter()
        .filter(|b| **b >= 9 && **b <= 13 || **b >= 32)
        .count();
    let ratio = printable as f64 / head.len() as f64;
    ratio >= 0.85
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parser() -> Parser {
        Parser::new(PipelineOptions::default()).unwrap()
    }

    #[test]
    fn domain_filters_match_email_domain_only() {
        let opts = PipelineOptions { allow_domains: vec!["gmail.com".into()], ..PipelineOptions::default() };
        let p = Parser::new(opts).unwrap();
        assert!(p.parse_line("gmail.com@outlook.com:pw").credential.is_none());
        assert!(p.parse_line("bob@gmail.com:pw").credential.is_some());
        let opts = PipelineOptions { filter_domains: vec!["gmail.com".into()], ..PipelineOptions::default() };
        let p = Parser::new(opts).unwrap();
        assert!(p.parse_line("gmail.com@outlook.com:pw").credential.is_some());
        assert!(p.parse_line("bob@gmail.com:pw").credential.is_none());
    }

    #[test]
    fn path_login_with_dot_is_not_treated_as_host() {
        let p = parser();
        let c = p.parse_line("https://site.com/john.smith:secret").credential.unwrap();
        assert_eq!((c.login.as_str(), c.password.as_str()), ("john.smith", "secret"));
    }

    #[test]
    fn source_host_uses_url_authority() {
        let p = parser();
        assert_eq!(p.source_host("https://john.smith:pw@real.example").as_deref(), Some("real.example"));
        assert_eq!(p.source_host("www.site.com/a/b/alice@example.com:pw").as_deref(), Some("site.com"));
        assert_eq!(p.source_host("https://site.com/path:dave:pa:ss:word").as_deref(), Some("site.com"));
    }

    #[test]
    fn email_variants_expand_bare_logins_only() {
        let opts = PipelineOptions { email_variants: true, ..PipelineOptions::default() };
        let p = Parser::new(opts).unwrap();
        let bare = p.parse_line("alice:secret").credential.unwrap();
        let exp = p.expand_entries(&bare);
        assert_eq!(exp.len(), EMAIL_VARIANT_DOMAINS.len());
        assert!(exp.contains(&"alice@gmail.com:secret".to_string()));
        assert!(exp.contains(&"alice@outlook.com:secret".to_string()));
        let email = p.parse_line("alice@company.com:secret").credential.unwrap();
        assert_eq!(p.expand_entries(&email), vec!["alice@company.com:secret".to_string()]);
    }

    #[test]
    fn email_variants_all_expands_every_line() {
        let opts = PipelineOptions { email_variants_all: true, ..PipelineOptions::default() };
        let p = Parser::new(opts).unwrap();
        let bare = p.parse_line("alice:secret").credential.unwrap();
        let exp = p.expand_entries(&bare);
        assert_eq!(exp.len(), EMAIL_VARIANT_DOMAINS.len());
        assert!(exp.contains(&"alice@gmail.com:secret".to_string()));
        assert!(!exp.contains(&"alice:secret".to_string()));

        let common = p.parse_line("alice@gmail.com:secret").credential.unwrap();
        let exp = p.expand_entries(&common);
        assert_eq!(exp.len(), EMAIL_VARIANT_DOMAINS.len());
        assert!(exp.contains(&"alice@gmail.com:secret".to_string()));
        assert!(exp.contains(&"alice@outlook.com:secret".to_string()));

        let other = p.parse_line("alice@company.com:secret").credential.unwrap();
        let exp = p.expand_entries(&other);
        assert_eq!(exp.len(), EMAIL_VARIANT_DOMAINS.len() + 1);
        assert_eq!(exp[0], "alice@company.com:secret");
        assert!(exp.contains(&"alice@gmail.com:secret".to_string()));
        assert!(exp.contains(&"alice@outlook.com:secret".to_string()));
    }

    #[test]
    fn colon_logins_are_rejected() {
        let opts = PipelineOptions {
            custom_regex: Some(r"LOGIN=(?P<user>\S+)\s+PASS=(?P<pass>\S+)".into()),
            ..PipelineOptions::default()
        };
        let p = Parser::new(opts).unwrap();
        assert!(p.parse_line("LOGIN=alice:dev PASS=secret").credential.is_none());
        let c = p.parse_line("LOGIN=alice PASS=secret").credential.unwrap();
        assert_eq!((c.login.as_str(), c.password.as_str()), ("alice", "secret"));
    }
}
