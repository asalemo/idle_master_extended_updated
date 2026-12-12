use crate::Result;
use reqwest::{
    Url,
    blocking::Client,
    header::{COOKIE, HeaderValue},
    redirect::Policy,
};
use scraper::{Html, Selector};
use std::{collections::BTreeMap, io::Read, time::Duration};

#[derive(Debug, PartialEq)]
pub struct Badge {
    pub title: String,
    pub issue: Option<&'static str>,
    pub remaining: Option<u32>,
}

#[derive(Default)]
struct Page {
    games: BTreeMap<u32, Badge>,
    last: u32,
}

fn remaining(text: &str) -> Option<u32> {
    let lower = text.trim().trim_end_matches('.').to_ascii_lowercase();
    match lower.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["no", "more", "card", "drops", "remaining"] | ["no", "card", "drops", "remaining"] => {
            Some(0)
        }
        [n, "card", "drop" | "drops", "remaining"] => n.parse().ok(),
        _ => None,
    }
}

fn parse(html: &str) -> Result<Page> {
    let doc = Html::parse_document(html);
    let select = |s: &str| Selector::parse(s).unwrap();
    if doc
        .select(&select(".badges_sheet, .badge_row"))
        .next()
        .is_none()
    {
        return Err("Missing badge list. Check Steam Community sign-in or page format.");
    }
    let base = Url::parse("https://steamcommunity.com/").unwrap();
    let mut page = Page {
        last: 1,
        ..Page::default()
    };
    for url in doc
        .select(&select("a.pagelink"))
        .filter_map(|el| base.join(el.attr("href")?).ok())
    {
        for (_, v) in url.query_pairs().filter(|(k, _)| k == "p") {
            if let Ok(n) = v.parse() {
                page.last = page.last.max(n);
            }
        }
    }
    let overlay = select("a.badge_row_overlay");
    let title = select(".badge_title");
    let count = select(".progress_info_bold");
    for row in doc.select(&select(".badge_row")) {
        let Some(url) = row
            .select(&overlay)
            .next()
            .and_then(|el| base.join(el.attr("href")?).ok())
        else {
            continue;
        };
        if url.query_pairs().any(|(k, v)| k == "border" && v == "1") {
            continue;
        }
        let Some((_, tail)) = url.path().rsplit_once("/gamecards/") else {
            continue;
        };
        let Ok(id) = tail.trim_end_matches('/').parse::<u32>() else {
            continue;
        };
        if id == 0 {
            continue;
        }
        let title = row
            .select(&title)
            .next()
            .and_then(|el| el.text().find(|t| !t.trim().is_empty()))
            .unwrap_or("")
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        let text = row
            .select(&count)
            .next()
            .map(|el| el.text().collect::<String>());
        let remaining = text.as_deref().and_then(remaining);
        let issue = match text.as_deref() {
            None => Some("missing"),
            Some(t) if t.trim().is_empty() => Some("empty"),
            Some(_) if remaining.is_none() => Some("format"),
            _ => None,
        };
        page.games.insert(
            id,
            Badge {
                title,
                remaining,
                issue,
            },
        );
    }
    Ok(page)
}

fn session(value: &str) -> Result<(u64, HeaderValue)> {
    let error = "Invalid Steam Community session format";
    let (id, token) = value
        .split_once("%7C%7C")
        .or_else(|| value.split_once("||"))
        .ok_or(error)?;
    if id.len() != 17
        || !id.bytes().all(|b| b.is_ascii_digit())
        || token.is_empty()
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.%~".contains(&b))
    {
        return Err(error);
    }
    let mut header =
        HeaderValue::from_str(&format!("steamLoginSecure={id}%7C%7C{token}")).map_err(|_| error)?;
    header.set_sensitive(true);
    Ok((id.parse().map_err(|_| error)?, header))
}

fn badge_redirect(url: &Url) -> bool {
    if url.scheme() != "https"
        || url.host_str() != Some("steamcommunity.com")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return false;
    }
    matches!(url.path().trim_matches('/').split('/').collect::<Vec<_>>().as_slice(),
        ["id" | "profiles", name, "badges"] if !name.is_empty())
        || matches!(url.path().trim_matches('/').split('/').collect::<Vec<_>>().as_slice(),["id"|"profiles",name,"gamecards",app] if !name.is_empty() && app.parse::<u32>().is_ok())
}

fn read(client: &Client, id: u64, cookie: &HeaderValue, index: u32) -> Result<Page> {
    parse(&html(
        client,
        id,
        cookie,
        format!("badges/?l=english&p={index}"),
    )?)
}
fn html(client: &Client, id: u64, cookie: &HeaderValue, path: String) -> Result<String> {
    let url = format!("https://steamcommunity.com/profiles/{id}/{path}");
    let response = crate::guard::request(|| client.get(&url).header(COOKIE, cookie.clone()))?;
    match response.status().as_u16() {
        200 => (),
        301..=399 | 401 | 403 => {
            return Err("Steam refused or redirected the request. Check the session.");
        }
        429 => return Err("Steam rate limit reached. Try later."),
        _ => return Err("Unexpected Steam HTTP response"),
    }
    let mut body = String::new();
    const LIMIT: u64 = 8 * 1024 * 1024;
    response
        .take(LIMIT + 1)
        .read_to_string(&mut body)
        .map_err(|_| "Cannot read Steam response")?;
    if body.len() > LIMIT as usize {
        return Err("Badge page exceeds size limit");
    }
    let signed_in = body
        .split("g_steamID")
        .skip(1)
        .filter_map(|s| s.trim_start().strip_prefix('='))
        .filter_map(|s| s.split(';').next())
        .any(|s| s.trim().trim_matches(['\'', '"']) == id.to_string());
    if !signed_in {
        return Err("Steam Community did not confirm the signed-in account");
    }
    Ok(body)
}

pub struct Web {
    pub id: u64,
    pub cookie: HeaderValue,
    client: Client,
}
impl Web {
    pub fn count(&self, app: u32) -> Result<Option<u32>> {
        Ok(self.inspect(app)?.0)
    }
    pub fn inspect(&self, app: u32) -> Result<(Option<u32>, &'static str)> {
        let body = html(
            &self.client,
            self.id,
            &self.cookie,
            format!("gamecards/{app}/?l=english"),
        )?;
        individual(&body)
    }
}
pub fn benchmark() -> Result<()> {
    let mut total = 0u64;
    let fixture = "<div class='badge_title_stats'><span class='progress_info_bold'>4 card drops remaining</span></div>";
    individual(fixture)?;
    println!("READY");
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).map_err(|_| "stdin")?;
    for _ in 0..100000 {
        total += u64::from(
            individual(std::hint::black_box(fixture))?
                .0
                .ok_or("missing")?,
        );
    }
    println!("{total}");
    Ok(())
}
fn individual(body: &str) -> Result<(Option<u32>, &'static str)> {
    let doc = Html::parse_document(body);
    static SELECTOR: std::sync::LazyLock<Selector> = std::sync::LazyLock::new(|| {
        Selector::parse(".badge_title_stats_content .progress_info_bold, .badge_title_stats .progress_info_bold").unwrap()
    });
    let sel = &*SELECTOR;
    let mut reason = "missing";
    for el in doc.select(sel) {
        let text = el.text().collect::<String>();
        if let Some(count) = remaining(&text) {
            return Ok((Some(count), "confirmed"));
        }
        reason = if text.trim().is_empty() {
            "empty"
        } else {
            "format"
        };
    }
    Ok((None, reason))
}
pub fn scan(
    check_only: bool,
    source: crate::auth::Source,
    remember: bool,
) -> Result<(Web, BTreeMap<u32, Badge>, u32)> {
    scan_with(check_only, crate::auth::obtain(source)?, remember)
}
pub fn scan_with(
    check_only: bool,
    value: zeroize::Zeroizing<String>,
    remember: bool,
) -> Result<(Web, BTreeMap<u32, Badge>, u32)> {
    let (id, cookie) = session(&value)?;
    let client = Client::builder()
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() <= 2 && badge_redirect(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|_| "Cannot initialize HTTPS")?;
    let mut page = read(&client, id, &cookie, 1)?;
    if remember {
        crate::auth::save(&value)?;
        println!("Session saved for this system user.");
    }
    drop(value);
    println!("Steam Community authenticated. First badge page readable.");

    let mut index = 1;
    crate::queue::scan_progress(index, page.last);
    while !check_only && index < page.last {
        if crate::worker::STOP.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("Stopped");
        }
        if index >= 500 {
            return Err("Pagination limit reached. Results incomplete.");
        }
        index += 1;
        std::thread::sleep(Duration::from_millis(750));
        let next = read(&client, id, &cookie, index)?;
        page.last = page.last.max(next.last);
        page.games.extend(next.games);
        crate::queue::scan_progress(index, page.last);
    }
    Ok((Web { id, cookie, client }, page.games, index))
}
pub fn fetch(
    check_only: bool,
    source: crate::auth::Source,
    remember: bool,
    summary: bool,
) -> Result<()> {
    let (_, items, index) = scan(check_only, source, remember)?;
    if check_only {
        return Ok(());
    }
    let mut total = 0u64;
    let mut unknown = 0;
    let mut eligible = 0;
    let games = items.len();
    for (app, game) in items {
        match game.remaining {
            Some(0) => continue,
            Some(n) => {
                total += u64::from(n);
                eligible += 1;
                if !summary {
                    println!("{app}\t{n}\t{}", game.title)
                }
            }
            None => {
                unknown += 1;
                if !summary {
                    println!("{app}\t?\t{}", game.title)
                }
            }
        }
    }
    println!(
        "Pages: {index}. Games: {games}. With drops: {eligible}. Confirmed remaining drops: {total}. Unknown counters: {unknown}."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_are_strict() {
        assert_eq!(remaining("1 card drop remaining."), Some(1));
        assert_eq!(remaining("No more card drops remaining"), Some(0));
        assert_eq!(remaining("4 hours"), None);
        assert!(parse("<form>Login</form>").is_err());
    }
    #[test]
    fn paginated_normal_badges_only() {
        let html = r#"<a class="pagelink" href="?l=english&amp;p=3"></a>
        <div class="game badge_row"><a class="badge_row_overlay" href="/gamecards/42/"></a>
        <div class="badge_title">A &amp; B<span>stats</span></div>
        <span class="progress_info_bold">4&nbsp;card drops remaining</span></div>
        <div class="badge_row"><a class="badge_row_overlay" href="/gamecards/42/?border=1"></a></div>
        <div class="badge_row"><a class="badge_row_overlay" href="/gamecards/43/"></a></div>"#;
        let page = parse(html).unwrap();
        assert_eq!(page.last, 3);
        assert_eq!(
            page.games[&42],
            Badge {
                title: "A & B".into(),
                issue: None,
                remaining: Some(4)
            }
        );
        assert_eq!(page.games[&43].remaining, None);
    }
    #[test]
    fn session_header_is_sensitive_and_single() {
        assert!(
            session("76561198000000000||example")
                .unwrap()
                .1
                .is_sensitive()
        );
        assert!(session("76561198000000000||x;other=bad").is_err());
    }
}

#[test]
fn restrict_redirects_to_steam_badges() {
    assert!(badge_redirect(
        &Url::parse("https://steamcommunity.com/id/name/badges/?p=2").unwrap()
    ));
    for url in [
        "http://steamcommunity.com/id/name/badges/",
        "https://example.com/profiles/1/badges/",
        "https://steamcommunity.com/login/",
    ] {
        assert!(!badge_redirect(&Url::parse(url).unwrap()));
    }
}
