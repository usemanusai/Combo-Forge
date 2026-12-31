use crate::engine::{detect_delimiter, Parser};
use crate::fold::fold_login;
use crate::strength;
use cf_core::config::PipelineOptions;
use cf_core::model::Credential;
use cf_core::Result;

pub fn run() -> Result<()> {
    run_silent()?;
    println!("CF-PARSE SELFTEST OK — all assertions passed.");
    Ok(())
}

pub fn run_silent() -> Result<()> {
    let parser = Parser::new(PipelineOptions::default())?;
    let cases: Vec<(&str, Option<(&str, &str)>)> = vec![
        ("https://www.example.com:alice@example.com:Summer2024", Some(("alice@example.com", "Summer2024"))),
        ("bob:qwerty123", Some(("bob", "qwerty123"))),
        ("https://site.com/path:dave:pa:ss:word", Some(("dave", "pa:ss:word"))),
        ("https://site.com:kev:1nsecure", Some(("kev", "1nsecure"))),
        ("http://user:pass@site.com:8080/x", Some(("user", "pass"))),
        ("eve | letmein", Some(("eve", "letmein"))),
        ("eve;letmein", Some(("eve", "letmein"))),
        ("eve\tletmein", Some(("eve", "letmein"))),
        ("eve@mail.com letmein", Some(("eve@mail.com", "letmein"))),
        ("www.site.com:frank:pa55", Some(("frank", "pa55"))),
        ("www.site.com/a/b/hank:a:b", Some(("hank", "a:b"))),
        ("chrome://extensions", None),
        ("t.me/channel", None),
        ("Profile:Default", None),
        ("android://com.app", None),
        ("https://example.com/", None),
        ("", None),
        ("bo\u{200b}b:pa\u{feff}ss", Some(("bob", "pass"))),
    ];
    let mut failures: Vec<String> = Vec::new();
    for (line, want) in &cases {
        let got = parser.parse_line(line).credential;
        let got_pair = got.as_ref().map(|c| (c.login.as_str(), c.password.as_str()));
        if got_pair != *want {
            failures.push(format!("extract({line:?}) got {got_pair:?} want {want:?}"));
        }
    }
    // delimiter
    if detect_delimiter(&["a,b".into(), "c,d".into()]) != ',' {
        failures.push("detect_delimiter comma".into());
    }
    if detect_delimiter(&["a:b".into(), "c:d".into()]) != ':' {
        failures.push("detect_delimiter colon".into());
    }
    // strength
    if strength::score("P@ssw0rd!2024") <= strength::score("123456") {
        failures.push("strength order".into());
    }
    if strength::bucket_name(0) != "weak" || strength::bucket_name(95) != "elite" {
        failures.push("strength buckets".into());
    }
    // fold
    if fold_login("J.Doe+promo@googlemail.com") != "jdoe@gmail.com" {
        failures.push("fold gmail".into());
    }
    if fold_login("Bob") != "bob" {
        failures.push("fold bare".into());
    }
    // variants
    let opts = PipelineOptions { email_variants: true, ..PipelineOptions::default() };
    let p2 = Parser::new(opts)?;
    let v = p2.expand_entries(&Credential { login: "bob".into(), password: "pw".into() });
    if v.len() != 16 {
        failures.push(format!("email variants: {}", v.len()));
    }
    // filters
    let opts = PipelineOptions { filter_domains: vec!["gmail.com".into()], ..PipelineOptions::default() };
    let p3 = Parser::new(opts)?;
    if p3.parse_line("a@gmail.com:p").credential.is_some() {
        failures.push("domain filter".into());
    }
    let opts = PipelineOptions { min_strength: Some(40), ..PipelineOptions::default() };
    let p4 = Parser::new(opts)?;
    if p4.parse_line("a:123456").credential.is_some() {
        failures.push("min strength".into());
    }
    // custom regex
    let opts = PipelineOptions {
        custom_regex: Some(r"LOGIN=(?P<user>\S+)\s+PASS=(?P<pass>\S+)".into()),
        ..PipelineOptions::default()
    };
    let p5 = Parser::new(opts)?;
    let c = p5.parse_line("LOGIN=zed PASS=hunter2").credential;
    if c.map(|c| c.line()) != Some("zed:hunter2".to_string()) {
        failures.push("custom regex".into());
    }
    if failures.is_empty() {
        Ok(())
    } else {
        for f in &failures {
            eprintln!("FAIL: {f}");
        }
        Err(cf_core::CfError::Parse(format!("{} assertion(s) failed", failures.len())))
    }
}
