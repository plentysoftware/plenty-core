use super::*;
use serde_json::json;

const RECIPE_PAGE: &str = r#"<!doctype html><html><head><title>  Pavlova | Dishes with Dee </title>
<meta property="og:image" content="/img/pav.jpg">
<meta name="description" content="A soft pav">
<script type="application/ld+json">{"@context":"https://schema.org","@graph":[{"@type":"WebSite","name":"Dee"},
{"@type":"Recipe","name":"Pavlova","recipeIngredient":["4 egg whites","1 cup caster sugar"],"recipeInstructions":"Beat.
Bake."}]}</script>
<SCRIPT TYPE="Application/LD+JSON"><!-- [{"@type":"BreadcrumbList"}] --></SCRIPT>
<script type="application/ld+json">not json at all</script>
</head><body><h1>Pavlova</h1><p>Serves&nbsp;8</p><script>var x = 1;</script>
<ul><li itemprop="recipeIngredient">4 <b>egg</b> whites</li><li itemprop="recipeIngredient">  </li>
<li><meta itemprop="cookTime" content="PT1H"></li></ul><div itemprop="recipeInstructions">Mix.<br>Bake.</div></body></html>"#;

#[test]
fn json_ld_blocks_and_things() {
    let p = Page::parse(RECIPE_PAGE);
    let blocks = p.json_ld();
    // the broken block is left out; the one with a raw line break in a string is forgiven; the commented one reads
    assert_eq!(blocks.len(), 2);
    let r = things_of_type(&blocks, "Recipe");
    assert_eq!(r.len(), 1);
    assert_eq!(r[0]["name"], "Pavlova");
    assert_eq!(things_of_type(&blocks, "BreadcrumbList").len(), 1);
    assert!(things_of_type(&blocks, "Product").is_empty());
}

#[test]
fn types_in_every_shape() {
    let blocks = vec![
        json!([{"@type": "http://schema.org/Recipe", "name": "a"}]),
        json!({"@type": "WebPage", "mainEntity": {"@type": ["Recipe"], "name": "b"}}),
        json!({"@type": "Recipe", "name": "c", "@graph": [{"@type": "Recipe", "name": "inner"}]}),
    ];
    let names: Vec<_> = things_of_type(&blocks, "Recipe")
        .iter()
        .map(|o| o["name"].as_str().unwrap().to_string())
        .collect();
    // a Recipe's own insides aren't searched again
    assert_eq!(names, ["a", "b", "c"]);
    // nesting too deep is left alone, never a stack overflow
    let mut deep = json!({"@type": "Recipe"});
    for _ in 0..50 {
        deep = json!([deep]);
    }
    assert!(things_of_type(&[deep], "Recipe").is_empty());
}

#[test]
fn meta_microdata_title_text() {
    let p = Page::parse(RECIPE_PAGE);
    assert_eq!(p.meta("og:image").as_deref(), Some("/img/pav.jpg"));
    assert_eq!(p.meta("OG:IMAGE").as_deref(), Some("/img/pav.jpg"));
    assert_eq!(p.meta("description").as_deref(), Some("A soft pav"));
    assert_eq!(p.meta("twitter:image"), None);
    assert_eq!(p.microdata("recipeIngredient"), ["4 egg whites"]);
    assert_eq!(p.microdata("cookTime"), ["PT1H"]);
    assert_eq!(p.microdata("recipeInstructions"), ["Mix.\nBake."]);
    assert_eq!(p.title(), "Pavlova | Dishes with Dee");
    let text = p.text();
    assert!(text.starts_with("Pavlova\nServes 8"));
    assert!(!text.contains("var x"));
}

#[test]
fn plain_words() {
    assert_eq!(
        plain("<p>One</p><p>Two &amp; three</p>"),
        "One\nTwo & three"
    );
    assert_eq!(
        plain("Heat to 180&deg;C &frac12; way"),
        "Heat to 180°C ½ way"
    );
    assert_eq!(plain("a<br/>b<br />c"), "a\nb\nc");
    assert_eq!(plain(""), "");
    assert_eq!(plain("5 < 6 and 7 > 2"), "5 < 6 and 7 > 2");
}

#[test]
fn character_sets() {
    assert_eq!(
        page_text(b"\x93hi\x94", "text/html; charset=windows-1252"),
        "\u{201c}hi\u{201d}"
    );
    assert_eq!(
        page_text(b"<meta charset=\"iso-8859-1\">caf\xe9", ""),
        "<meta charset=\"iso-8859-1\">café"
    );
    assert_eq!(
        page_text(b"bad \xff byte", "text/html; charset=utf-8"),
        "bad \u{fffd} byte"
    );
}

#[test]
fn addresses_made_whole() {
    let b = "https://example.com:8443/a/b/c.html";
    assert_eq!(resolve(b, "d.jpg"), "https://example.com:8443/a/b/d.jpg");
    assert_eq!(resolve(b, "../d.jpg"), "https://example.com:8443/a/d.jpg");
    assert_eq!(resolve(b, "./x/"), "https://example.com:8443/a/b/x/");
    assert_eq!(
        resolve(b, "?p=2"),
        "https://example.com:8443/a/b/c.html?p=2"
    );
    assert_eq!(
        resolve("https://[2606:4700::1111]/x", "y"),
        "https://[2606:4700::1111]/y"
    );
    assert_eq!(resolve(b, "javascript:void(0)"), "");
    assert_eq!(resolve(b, "data:image/png;base64,AAAA"), "");
    assert_eq!(resolve("not a url", "a.jpg"), "");
    assert_eq!(
        find_url("(see https://a.com/x)").as_deref(),
        Some("https://a.com/x")
    );
    assert_eq!(
        find_url("HTTP://A.COM/x").as_deref(),
        Some("HTTP://A.COM/x")
    );
}

fn fixed(ip: &'static str) -> impl Fn(&str) -> Option<Vec<IpAddr>> {
    move |_: &str| Some(vec![ip.parse().unwrap()])
}

#[test]
fn public_or_not() {
    // 0.20.4's own cases (SyncPartsTest.photosOnlyFromTheInternet)
    let any = fixed("1.1.1.1");
    for url in [
        "http://127.0.0.1/a.jpg",
        "http://localhost/a.jpg",
        "http://10.69.1.11:8788/a.jpg",
        "http://192.168.1.1/a.jpg",
        "http://169.254.169.254/latest",
        "http://100.100.1.1/a.jpg",
        "http://[::1]/a.jpg",
        "http://[fd12:3456::1]/a.jpg",
        "not a link",
        "http://0.0.0.0/",
        "http://224.0.0.1/",
        "http://nas/",
        "http://printer.local/",
    ] {
        assert!(!is_public(url, &any), "{url}");
    }
    assert!(is_public("https://1.1.1.1/a.jpg", &any));
    assert!(is_public("https://[2606:4700::1111]/a.jpg", &any));
    // a name pointing into the home network, or one that can't be looked up
    assert!(!is_public(
        "https://sneaky.example.com/",
        &fixed("10.0.0.1")
    ));
    assert!(!is_public("https://gone.example.com/", &|_: &str| None));
    assert!(!is_public("https://empty.example.com/", &|_: &str| Some(
        vec![]
    )));
    // one address of several in the home network is enough to refuse
    let mixed = |_: &str| {
        Some(vec![
            "8.8.8.8".parse().unwrap(),
            "192.168.0.2".parse().unwrap(),
        ])
    };
    assert!(!is_public("https://mixed.example.com/", &mixed));
}

#[test]
fn hops() {
    let public = fixed("93.184.216.34");
    let home = fixed("192.168.1.20");
    assert_eq!(
        next_hop("https://example.com/r", None, &public).as_deref(),
        Ok("https://example.com/r")
    );
    // a redirect from a confirmed home link to somewhere else at home is refused
    assert_eq!(
        next_hop("http://router.lan/", Some("mealie.lan"), &home),
        Err(HopProblem::OwnNetwork)
    );
    assert_eq!(
        next_hop("http://[FD00::1]/x", Some("[fd00::1]"), &home).as_deref(),
        Ok("http://[FD00::1]/x")
    );
    assert_eq!(next_hop("", None, &public), Err(HopProblem::NotWeb));
    assert_eq!(host_of("https://Example.COM./x"), "example.com");
}
