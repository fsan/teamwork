# Web access recipes

Copy-paste commands for the `web-access` skill. All commands assume the standard
browser headers:

```bash
UA='Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36'
```

## Blocker troubleshooting

| Symptom | Meaning | Next step |
|---|---|---|
| 403 body: `Blocked by egress policy: not_in_allowlist` / `no_internet` | Local chat policy denied the host | Ask user to add the host in Network settings; do not retry |
| 407 `Proxy Authentication Required` | Proxy token missing/env broken | Ensure `HTTP_PROXY`/`HTTPS_PROXY` are intact; don't override them |
| 403 with `Just a moment...`, `cf-challenge`, `Attention Required` | Cloudflare/WAF bot challenge | Try reader (Step 2); if still challenged, use Wayback/API |
| 403 `Access Denied` / `Request blocked` | WAF or geo/IP block | Reader, archive, or alternate source |
| 429 `Too Many Requests` | Rate limit | Back off (honor `Retry-After`), serialize requests, reduce volume |
| 402 / login wall / metered paywall | Paywall | Wayback/archive for a public snapshot; respect terms; don't bypass auth |
| 202 with `anomaly` / captcha HTML | Search engine bot check | Use the DDG Lite POST recipe or Bing RSS |
| 200 but empty/`Enable JavaScript` | Client-rendered SPA | Reader service or site API/RSS |
| 200 binary/garbage bytes | Compressed or non-HTML | Add `--compressed`; check `file`; use a PDF/JSON-aware path |
| TLS/connection reset on `curl` | Fingerprint or network block | Reader/API/archive; don't loop retries |

## DuckDuckGo Lite search (POST form, browser headers)

```bash
QUERY='site:docs.python.org asyncio timeout'
curl -sS --max-time 25 -A "$UA" \
  -H 'Accept-Language: en-US,en;q=0.9' \
  -H 'Referer: https://lite.duckduckgo.com/' \
  --data-urlencode "q=$QUERY" \
  'https://lite.duckduckgo.com/lite/' \
| python3 -c '
import re, sys, html, urllib.parse
s = sys.stdin.read()
for m in re.finditer(r"<a[^>]*href=\"([^\"]+)\"[^>]*class=.result-link.[^>]*>(.*?)</a>", s, re.S):
    title = html.unescape(re.sub("<[^>]+>", "", m.group(2))).strip()
    url = html.unescape(m.group(1))
    if "uddg=" in url:
        url = urllib.parse.unquote(url.split("uddg=", 1)[1].split("&", 1)[0])
    print("-", title, "\n ", url)
'
```

## Bing RSS search

```bash
QUERY='python asyncio timeout best practices 2026'
ENC=$(python3 -c 'import urllib.parse,sys; print(urllib.parse.quote(sys.argv[1]))' "$QUERY")
curl -sS --max-time 20 -A "$UA" "https://www.bing.com/search?format=rss&q=$ENC" \
| python3 -c '
import sys, xml.etree.ElementTree as ET
for i in ET.fromstring(sys.stdin.read()).iter("item"):
    print("-", i.findtext("title"), "\n ", i.findtext("link"), "\n ", (i.findtext("description") or "")[:160])
'
```

## HTML to text (Python stdlib)

```bash
python3 - /tmp/page.html > /tmp/page.txt <<'PY'
from html.parser import HTMLParser
import html, re, sys

class TextExtractor(HTMLParser):
    def __init__(self):
        super().__init__()
        self.out, self.skip = [], 0

    def handle_starttag(self, tag, attrs):
        if tag in ("script", "style", "noscript", "svg", "template"):
            self.skip += 1
        elif tag in ("p", "div", "br", "li", "h1", "h2", "h3", "h4", "tr", "section", "article"):
            self.out.append("\n")

    def handle_endtag(self, tag):
        if tag in ("script", "style", "noscript", "svg", "template") and self.skip:
            self.skip -= 1

    def handle_data(self, data):
        if not self.skip:
            self.out.append(data)

p = TextExtractor()
p.feed(open(sys.argv[1], encoding="utf-8", errors="replace").read())
text = html.unescape("".join(p.out))
text = re.sub(r"[ \t]+", " ", text)
text = re.sub(r"\n\s*\n+", "\n\n", text)
print(text.strip())
PY
```

## Jina Reader

```bash
TARGET='https://example.com/article?id=42'
ENC=$(python3 -c 'import urllib.parse,sys; print(urllib.parse.quote(sys.argv[1], safe=""))' "$TARGET")
curl -sS --max-time 40 -H 'Accept: text/plain' -o /tmp/article.md \
  -w '%{http_code} %{size_download}\n' "https://r.jina.ai/$ENC"
# Success: file starts with "Title:" and "Markdown Content:".
# Failure: HTTP 429 (rate limit, ~20 rpm/IP) or body mentions CAPTCHA/Just a moment.
```

## Wayback Machine

```bash
URL='example.com/removed-page'

# Closest snapshot metadata
curl -sS --max-time 20 "https://archive.org/wayback/available?url=$URL" | jq '.archived_snapshots.closest'

# Latest snapshot, original content without toolbar
curl -sSL --compressed --max-time 40 -o /tmp/archived.html \
  -w '%{http_code} %{size_download} %{url_effective}\n' \
  "https://web.archive.org/web/2026id_/https://$URL"

# Convert to text with the HTML extractor above
```

## GitHub API

```bash
# Repository metadata
curl -sS -H 'Accept: application/vnd.github+json' \
  ${GH_TOKEN:+-H "Authorization: Bearer $GH_TOKEN"} \
  'https://api.github.com/repos/owner/repo' | jq '{full_name,description,stargazers_count,default_branch}'

# Search issues/PRs
curl -sS -G -H 'Accept: application/vnd.github+json' \
  ${GH_TOKEN:+-H "Authorization: Bearer $GH_TOKEN"} \
  --data-urlencode 'q=repo:owner/repo "error message"' \
  'https://api.github.com/search/issues' | jq -r '.items[:5][] | "\(.html_url) | \(.title)"'

# Raw file at a branch/tag
curl -sS 'https://raw.githubusercontent.com/owner/repo/main/README.md' | head -60
```

Unauthenticated requests are limited to 60/hour; check `x-ratelimit-remaining` on errors or rate limits.

## Hacker News (Algolia)

```bash
curl -sS 'https://hn.algolia.com/api/v1/search?query=web%20scraping&tags=story&hitsPerPage=10' \
| jq -r '.hits[] | "\(.points) points | \(.title) | https://news.ycombinator.com/item?id=\(.objectID)"'
```

## Wikipedia

```bash
# Summary
curl -sS 'https://en.wikipedia.org/api/rest_v1/page/summary/Web_scraping' \
| jq -r '.title, .extract, .content_urls.desktop.page'

# Search
curl -sS -G --data-urlencode 'srsearch=web scraping python' \
  'https://en.wikipedia.org/w/api.php?action=query&list=search&format=json' \
| jq -r '.query.search[] | "\(.title) | \(.snippet | gsub("<[^>]+>"; ""))"'
```

## arXiv

```bash
curl -sS 'https://export.arxiv.org/api/query?search_query=all:%22web%20scraping%22&sortBy=submittedDate&sortOrder=descending&max_results=5' \
| python3 -c '
import sys, xml.etree.ElementTree as ET
ns = {"a": "http://www.w3.org/2005/Atom"}
for e in ET.fromstring(sys.stdin.read()).findall("a:entry", ns):
    print("-", e.findtext("a:title", default="", namespaces=ns).strip())
    print(" ", e.findtext("a:id", default="", namespaces=ns))
'
```

## Find a feed for a site

```bash
curl -sSL --compressed --max-time 20 -A "$UA" 'https://example.com/' \
| rg -o '<link[^>]+type=["'\'']application/(rss|atom)\+xml["'\''][^>]*>' | head -5
# Or probe common paths:
for p in feed.xml rss.xml atom.xml index.xml feed/ rss/; do
  curl -sS -o /dev/null -w "%{http_code} $p\n" -A "$UA" "https://example.com/$p"
done
```
