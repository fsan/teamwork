---
name: web-access
description: Fetch web pages, search the web, and work around common blockers such as bot checks (403/429/202), Cloudflare challenges, JavaScript-only pages, paywalls, and egress-proxy allowlists. Use when asked to look something up online, read or research a URL, or when a fetch returns a block page, empty body, or "Blocked by egress policy".
---

# Web access

Use the cheapest reliable path first, and escalate when blocked. Save fetched text under `/tmp/` (or the workspace when the user wants a deliverable), and cite the final URL you actually read.

## Environment rules

- Outbound HTTP goes through the per-chat egress proxy already configured via `HTTP_PROXY` / `HTTPS_PROXY` (and `NO_PROXY` for internal services). **Do not unset, replace, or bypass the proxy**; there is no direct route to the internet.
- The available CLI tools are `curl`, `jq`, `python3` (stdlib), `node`, and `rg`. Do not assume a browser, `pip install`, or `lynx` exists.
- The proxy allowlists **hostnames** (TLS is not inspected). If a fetch fails with HTTP 403 whose body says `Blocked by egress policy: not_in_allowlist` (or `no_internet`), the site is not reachable from this chat. Report the exact host and ask the user to add it in the chat's **Network** settings; do not retry or look for a bypass.
- Common hosts worth allowlisting for this skill: `r.jina.ai`, `web.archive.org`, `archive.org`, `lite.duckduckgo.com`, `html.duckduckgo.com`, `www.bing.com`, `api.github.com`, `raw.githubusercontent.com`, `github.com`, `en.wikipedia.org`, `hn.algolia.com`, `export.arxiv.org`, `archive.ph`.
- Respect robots.txt, site terms, rate limits, and copyright. Do not solve CAPTCHAs, use stolen credentials/cookies, or attempt authenticated paywall circumvention. Use public readers, archives, and APIs to reach content that is publicly accessible.

## Step 1 — Direct fetch with browser-like headers

```bash
UA='Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36'
curl -sSL --compressed --max-time 20 \
  -A "$UA" \
  -H 'Accept: text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8' \
  -H 'Accept-Language: en-US,en;q=0.9' \
  -o /tmp/page.html -w '%{http_code} %{size_download} %{url_effective}\n' \
  'https://example.com/page'
```

- Always pass `--compressed` (archived/raw responses are often gzip and look like binary without it) and `-L`.
- Add `-c /tmp/cookies -b /tmp/cookies` across requests when a site sets a consent/session cookie and then redirects.
- Inspect the status and first bytes (`file /tmp/page.html`, `head -c 300 /tmp/page.html`). A 200 can still be a block page: check `<title>` for `Just a moment`, `Access Denied`, `Attention Required`, `Security`, `Enable JavaScript`.
- Retry only transient failures (429, 500, 502, 503, 504) with exponential backoff (1s, 2s, 4s) and honor `Retry-After`. Never hammer 403/401/402 responses.
- To read local HTML, extract text with Python stdlib (recipe in `references/recipes.md`), or pipe through `rg -o` for a targeted snippet.

## Step 2 — Reader service for JS-heavy or blocked pages

Jina Reader renders pages (including JavaScript) and returns Markdown. It is free without a key, rate-limited to about 20 requests/minute per IP, and needs `r.jina.ai` allowed.

```bash
curl -sS --max-time 40 -H 'Accept: text/plain' \
  -o /tmp/page.md -w '%{http_code} %{size_download}\n' \
  'https://r.jina.ai/https://example.com/some/page?query=value'
```

- Pass the target URL after `/r.jina.ai/` unchanged (keep `https://`, encode spaces as `%20`).
- Output starts with `Title:`, `URL Source:`, then `Markdown Content:`. Read `/tmp/page.md` directly.
- If it contains `Warning: This page maybe requiring CAPTCHA` or title `Just a moment...`, the target is challenging the reader too — go to Step 4 (archives) or Step 3 (APIs/search).
- On 429, wait 60 seconds and reduce request count; do not parallelize reader requests.
- Never put secrets or tokens in a URL sent to a third-party reader.

## Step 3 — Search the web

Use DuckDuckGo Lite first (POST + form body + browser headers avoids the 202 `anomaly` challenge), then Bing RSS as fallback.

```bash
UA='Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36'
QUERY='web scraping python best practices'
curl -sS --max-time 25 -A "$UA" \
  -H 'Accept-Language: en-US,en;q=0.9' \
  -H 'Referer: https://lite.duckduckgo.com/' \
  --data-urlencode "q=$QUERY" \
  'https://lite.duckduckgo.com/lite/' \
| python3 -c '
import re, sys, html
s = sys.stdin.read()
for m in re.finditer(r"<a[^>]*href=\"([^\"]+)\"[^>]*class=.result-link.[^>]*>(.*?)</a>", s, re.S):
    print(" -", html.unescape(re.sub("<[^>]+>", "", m.group(2))).strip())
    print("  ", html.unescape(m.group(1)))
'
```

Bing RSS fallback (easy to parse, stable URLs):

```bash
curl -sS --max-time 20 -A "$UA" \
  "https://www.bing.com/search?format=rss&q=$(python3 -c 'import urllib.parse,sys; print(urllib.parse.quote(sys.argv[1]))' "$QUERY")" \
| python3 -c '
import sys, xml.etree.ElementTree as ET
for i in ET.fromstring(sys.stdin.read()).iter("item"):
    print(" -", i.findtext("title"), "\n  ", i.findtext("link"))
'
```

- Quote phrases, add `site:` / `-term`, and include the current year for fresh results.
- Sanity-check odd results: Bing occasionally returns irrelevant results for short multi-word queries; rephrase or switch engines.
- `html.duckduckgo.com` GET/POST and `lite.duckduckgo.com` GET commonly return HTTP 202 with an `anomaly`/captcha page. Brave/Mojeek/Startpage often return 429/403/303 from cloud IPs. Skip those instead of fighting them.
- Google HTML redirects/JS-walls; don't rely on it. `s.jina.ai` needs an API key.
- Search results are leads: fetch the chosen URL through Step 1, 2, or 4 before quoting content.

## Step 4 — Prefer APIs, RSS, and archives

For structured sources, call the API instead of scraping HTML (exact commands in `references/recipes.md`):

- GitHub: `api.github.com` (use `$GH_TOKEN` if set; unauthenticated is 60 req/hour) and `raw.githubusercontent.com` for files.
- Hacker News: `hn.algolia.com/api/v1/search?query=...`.
- Wikipedia: `en.wikipedia.org/api/rest_v1/page/summary/<Title>`.
- arXiv: `export.arxiv.org/api/query?search_query=...`.
- Blogs/docs/status pages: try `/feed.xml`, `/rss.xml`, `/atom.xml`, `/index.xml`, or find `<link rel="alternate" type="application/rss+xml">` in the page HTML.
- Reddit blocks cloud IPs on `.json`/`.rss` (403); find threads via search (`site:reddit.com`) and read through the reader/archive instead of retrying.

Wayback Machine for removed, blocked, or paywalled pages:

```bash
# 1) Find the closest snapshot
curl -sS --max-time 20 'https://archive.org/wayback/available?url=example.com/page' | jq '.archived_snapshots.closest'

# 2) Fetch the latest snapshot (id_ returns the original page without the Wayback toolbar)
curl -sSL --compressed --max-time 40 -o /tmp/archived.html -w '%{http_code} %{size_download}\n' \
  'https://web.archive.org/web/2026id_/https://example.com/page'
```

`archive.ph/newest/<url>` is a secondary archive; it sometimes has a challenge page.

## Step 5 — Report blockers honestly

If all paths fail, state: the URL, the HTTP status or block text from each attempt, which fallbacks were tried, and what the user could allowlist if it was a local policy denial. Never invent page content you could not retrieve.

## Additional references

- `references/recipes.md` — copy-paste commands for DDG Lite parsing, HTML-to-text extraction, Wayback, APIs (GitHub/HN/Wikipedia/arXiv), RSS discovery, and a blocker troubleshooting table.
