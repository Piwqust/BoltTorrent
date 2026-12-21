"""Issues and pull requests of BoltTorrent on GitHub, from the side of whoever works on them.

Every step marks the task on GitHub, so the person who reported it can see where it stands. It acts through
`gh` as the maintainer's account. Each note to a person is written for that task alone (what we understood,
what we will change, what they will see): there are no ready-made texts. Before posting, a note must pass the
unslop lint (`UNSLOP_LINT`, or ~/.claude/skills/unslop/scripts/lint.py) and must not look like a note posted
before; each step posts at most one note per task.

    py -3.12 -I -X utf8 tools/github_tasks.py list                            # what is open, its status, its branch
    py -3.12 -I -X utf8 tools/github_tasks.py take 12 --note-file n12.md      # start on #12: In progress, milestone
    py -3.12 -I -X utf8 tools/github_tasks.py take 5 --note-file pr5.md       # a pull request: also fetched into pr/5
    py -3.12 -I -X utf8 tools/github_tasks.py ready 12 --note-file r12.md     # done in the code: In review
    py -3.12 -I -X utf8 tools/github_tasks.py trailers                        # Fixes/Co-authored-by of the release commit
    py -3.12 -I -X utf8 tools/github_tasks.py released 2.5.0 --notes n.json   # after Publish: {"12": "…{url}…", "5": "…"}

Statuses as BoltTorrent uses them: Backlog (nobody has started), In progress (someone works on it),
In review (done in the code, waits for a release), Done (the release with it is out).
`--note TEXT` instead of a file; `--quiet` marks without a note; `--dry-run` changes nothing and still checks notes.
"""
import argparse
import difflib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = "Piwqust/BoltTorrent"
MAINTAINER = "Piwqust"
MILESTONE = "Next release"
ROOT = Path(__file__).resolve().parent.parent
RELEASE_SUBJECT = re.compile(r"^BoltTorrent (\d+\.\d+\.\d+)$")
MIN_WORDS = 12          # a note says something about this task, not just "Thanks!"
ALIKE = 0.75            # a note this close to an earlier one is a template: write it again
DRY = False
SOURCE = "main"


def run(args, data=None, check=True):
    r = subprocess.run(args, input=data, capture_output=True, text=True, encoding="utf-8", cwd=ROOT)
    if check and r.returncode:
        sys.exit(f"{' '.join(args[:4])} failed: {r.stderr.strip()[:400]}")
    return r.stdout


def api(path, method="GET", body=None):
    """gh api; a body goes as JSON on stdin, so texts with quotes and new lines stay as they are."""
    args = ["gh", "api", "-X", method, path]
    if body is not None:
        args += ["--input", "-"]
    if method != "GET" and DRY:
        print(f"   would {method} {path} {json.dumps(body, ensure_ascii=False)[:160] if body else ''}")
        return {}
    out = run(args, json.dumps(body) if body is not None else None)
    return json.loads(out) if out.strip() else {}


def api_list(path):
    sep = "&" if "?" in path else "?"
    items, page = [], 1
    while True:
        chunk = api(f"{path}{sep}per_page=100&page={page}")
        items += chunk
        if len(chunk) < 100:
            return items
        page += 1


def marker(kind):
    return f"<!-- bolttorrent:{kind} -->"


def strip_marker(body):
    return re.sub(r"\s*<!-- bolttorrent:[^>]*-->\s*$", "", body or "").strip()


# ---- the checks every note passes -----------------------------------------------------------------------
_earlier = None


def earlier_notes():
    """Notes the maintainer posted through this script anywhere in the repository."""
    global _earlier
    if _earlier is None:
        _earlier = [(c["html_url"], strip_marker(c["body"])) for c in api_list(f"repos/{REPO}/issues/comments")
                    if c["user"]["login"] == MAINTAINER and "<!-- bolttorrent:" in (c.get("body") or "")]
    return _earlier


def unslop(text):
    lint = Path(os.environ.get("UNSLOP_LINT") or Path.home() / ".claude/skills/unslop/scripts/lint.py")
    if not lint.exists():
        sys.exit(f"the unslop lint is not at {lint}: set UNSLOP_LINT, or pass --no-lint if you write by hand")
    out = subprocess.run([sys.executable, "-I", "-X", "utf8", str(lint), "-"], input=text, capture_output=True,
                         text=True, encoding="utf-8").stdout
    verdict = out.splitlines()[0].rsplit("·", 1)[-1].strip() if out else ""
    return verdict, out


def check_note(text, no_lint):
    words = len(re.findall(r"\w+", text))
    if words < MIN_WORDS:
        sys.exit(f"the note has {words} words: say what you understood and what will change for this person")
    for url, old in earlier_notes():
        if difflib.SequenceMatcher(None, text.lower(), old.lower()).ratio() >= ALIKE:
            sys.exit(f"the note is nearly the same as {url}: write one for this task")
    if not no_lint:
        verdict, out = unslop(text)
        if verdict != "чисто":
            sys.exit(f"the note does not pass the unslop lint ({verdict or 'no answer'}):\n{out}")
        print("   note checked: unslop lint clean, not like any earlier note")


def read_note(a):
    text = a.note if a.note else (Path(a.note_file).read_text(encoding="utf-8") if a.note_file else "")
    text = text.strip()
    if not text and not a.quiet:
        sys.exit("write a note for this task (--note or --note-file), or pass --quiet to mark it without one")
    if text:
        check_note(text, a.no_lint)
    return text


def post(n, kind, text):
    if not text:
        return
    if any(marker(kind) in (c.get("body") or "") for c in api_list(f"repos/{REPO}/issues/{n}/comments")):
        print(f"   a '{kind}' note is there already: nothing posted")
        return
    api(f"repos/{REPO}/issues/{n}/comments", "POST", {"body": f"{text}\n\n{marker(kind)}"})
    if not DRY:
        print(f"   note '{kind}' posted")
    earlier_notes().append(("this run", text))


# ---- GitHub state ---------------------------------------------------------------------------------------
def milestone(create=True):
    for m in api_list(f"repos/{REPO}/milestones?state=open"):
        if m["title"] == MILESTONE:
            return m["number"]
    if not create:
        return None
    m = api(f"repos/{REPO}/milestones", "POST", {
        "title": MILESTONE, "description": "What the next BoltTorrent version brings: issues being worked on and "
                                           "pull requests taken in."})
    return m.get("number")


def status_of(item):
    return (item.get("status") or {}).get("name") or "-"


def set_status(n, name):
    api(f"repos/{REPO}/issues/{n}", "PATCH", {"status": name})
    if not DRY:
        print(f"   status {name}")


def mark_taken(item):
    n = item["number"]
    if MAINTAINER not in {a["login"] for a in item["assignees"]}:
        api(f"repos/{REPO}/issues/{n}/assignees", "POST", {"assignees": [MAINTAINER]})
    m = milestone()
    if (item.get("milestone") or {}).get("number") != m:
        api(f"repos/{REPO}/issues/{n}", "PATCH", {"milestone": m})
    api(f"repos/{REPO}/issues/{n}/reactions", "POST", {"content": "eyes"})
    if not DRY:
        print(f"   assigned {MAINTAINER}, milestone '{MILESTONE}', 👀")


def check_account():
    login = api("user").get("login")
    if login != MAINTAINER:
        sys.exit(f"gh is signed in as {login}, not {MAINTAINER}: these steps speak for the maintainer")


def local_branches():
    return run(["git", "for-each-ref", "--format=%(refname:short)", "refs/heads/issues/", "refs/heads/pr/"],
               check=False).split()


# ---- commands ---------------------------------------------------------------------------------------------
def cmd_list(_):
    branches = local_branches()
    items = api_list(f"repos/{REPO}/issues?state=open")
    for i in sorted(items, key=lambda x: x["number"]):
        n = i["number"]
        mine = [b for b in branches if re.match(rf"^(issues/{n}(-|$)|pr/{n}$)", b)]
        kind = "PR   " if "pull_request" in i else "issue"
        print(f"#{n:<4} {kind} {status_of(i):<12} {(i.get('milestone') or {}).get('title') or '-':<13} "
              f"{','.join(l['name'] for l in i['labels']) or '-':<22} {','.join(mine) or '-':<24} {i['title'][:60]}")


def cmd_take(a):
    check_account()
    item = api(f"repos/{REPO}/issues/{a.number}")
    if item.get("state") != "open":
        sys.exit(f"#{a.number} is {item.get('state')}")
    print(f"#{a.number} {item['title']}")
    text = read_note(a)
    mark_taken(item)
    if "pull_request" in item:
        branch = f"pr/{a.number}"
        if DRY:
            print(f"   would fetch the pull request into {branch}")
        else:
            run(["git", "fetch", "--quiet", f"https://github.com/{REPO}.git",
                 f"refs/pull/{a.number}/head:refs/heads/{branch}"])
            print(f"   fetched into {branch}, its authors' commits untouched: work on top of it")
        post(a.number, "take-pr", text)
    else:
        if status_of(item) not in ("In progress", "In review"):
            set_status(a.number, "In progress")
        post(a.number, "take", text)


def cmd_ready(a):
    check_account()
    item = api(f"repos/{REPO}/issues/{a.number}")
    print(f"#{a.number} {item['title']}")
    if "pull_request" in item:
        sys.exit("a pull request stays open until its release: `released` closes it")
    text = read_note(a)
    mark_taken(item)
    set_status(a.number, "In review")
    post(a.number, "ready", text)


def release_commits():
    """Commits of the source branch since the previous release commit ("BoltTorrent X.Y.Z" by tools/release.ps1)."""
    toml = run(["git", "show", f"{SOURCE}:crates/bolttorrent_desktop/Cargo.toml"])
    found = re.search(r'(?m)^version\s*=\s*"([^"]+)"', toml)
    if not found:
        sys.exit("no version in crates/bolttorrent_desktop/Cargo.toml")
    current = found.group(1)
    for line in run(["git", "log", SOURCE, "--format=%H %s"]).splitlines():
        sha, subject = line.split(" ", 1)
        m = RELEASE_SUBJECT.match(subject)
        if m and m.group(1) != current:
            return f"{sha}..{SOURCE}"
    return SOURCE


def cmd_trailers(_):
    lines = []
    m = milestone(create=False)
    if m:
        for i in api_list(f"repos/{REPO}/issues?milestone={m}&state=all"):
            if "pull_request" not in i and status_of(i) == "In review":
                lines.append(f"Fixes #{i['number']}")
    own = {run(["git", "config", "user.email"], check=False).strip().lower()}
    seen, authors = set(), []
    for line in run(["git", "log", release_commits(), "--format=%an\t%ae"]).splitlines():
        name, mail = line.split("\t")
        key = mail.lower()
        if name == MAINTAINER or key in own or key.endswith("@anthropic.com") or key in seen:
            continue
        seen.add(key)
        authors.append(f"Co-authored-by: {name} <{mail}>")
    print("\n".join(sorted(lines, key=lambda s: int(s.split("#")[1])) + authors))


def cmd_released(a):
    check_account()
    tag = f"v{a.version}"
    rel = json.loads(run(["gh", "api", f"repos/{REPO}/releases/tags/{tag}"], check=False) or "{}")
    if not rel.get("html_url") or rel.get("draft"):
        sys.exit(f"{tag} is not published on GitHub yet: press Publish release first")
    url = rel["html_url"]
    m = milestone(create=False)
    if not m:
        sys.exit(f"no open milestone '{MILESTONE}'")
    items = api_list(f"repos/{REPO}/issues?milestone={m}&state=all")
    shipped = [i for i in items if "pull_request" in i or status_of(i) in ("In review", "Done") or i["state"] == "closed"]
    left = [i["number"] for i in items if i not in shipped]
    notes = json.loads(Path(a.notes).read_text(encoding="utf-8")) if a.notes else {}
    missing = [i["number"] for i in shipped if not (notes.get(str(i["number"])) or "").strip()]
    if missing:
        sys.exit(f"write a note for each of {', '.join(f'#{n}' for n in missing)} in --notes ({{\"N\": \"text\"}}; "
                 "{url} becomes the release link)")
    texts = {}
    for i in shipped:
        text = notes[str(i["number"])].replace("{url}", url).replace("{version}", a.version).strip()
        print(f"#{i['number']} {i['title'][:60]}")
        check_note(text, a.no_lint)
        earlier_notes().append(("this run", text))
        texts[i["number"]] = text
    for i in sorted(shipped, key=lambda x: x["number"]):
        n = i["number"]
        print(f"#{n} {'PR ' if 'pull_request' in i else ''}{i['title'][:60]}")
        if "pull_request" in i:
            post(n, f"released-{a.version}", texts[n])
            if i["state"] == "open":
                api(f"repos/{REPO}/pulls/{n}", "PATCH", {"state": "closed"})
                if not DRY:
                    print("   closed")
        else:
            if i["state"] == "open" or status_of(i) != "Done":
                set_status(n, "Done")
            post(n, f"released-{a.version}", texts[n])
    api(f"repos/{REPO}/milestones/{m}", "PATCH", {"title": a.version, "state": "closed"})
    print(f"milestone '{MILESTONE}' {'would become' if DRY else 'is now'} '{a.version}', closed")
    new = milestone()
    for n in left:
        api(f"repos/{REPO}/issues/{n}", "PATCH", {"milestone": new})
    print(f"new '{MILESTONE}'; still in work and moved there: {', '.join(f'#{n}' for n in left) or 'nothing'}")


def main():
    global DRY, SOURCE
    p = argparse.ArgumentParser(description=(__doc__ or "").split("\n\n")[0])
    sub = p.add_subparsers(dest="cmd", required=True)
    sub.add_parser("list")
    for name in ("take", "ready"):
        s = sub.add_parser(name)
        s.add_argument("number", type=int)
        s.add_argument("--note", help="the note to the person, written for this task")
        s.add_argument("--note-file", help="the note in a file (UTF-8)")
        s.add_argument("--quiet", action="store_true", help="mark the task without a note")
        s.add_argument("--no-lint", action="store_true", help="for a note written by hand, without the unslop lint")
        s.add_argument("--dry-run", action="store_true")
    s = sub.add_parser("trailers")
    s.add_argument("--source", default="main", help="the branch the release is made from")
    s = sub.add_parser("released")
    s.add_argument("version")
    s.add_argument("--notes", help='JSON {"12": "note for #12", ...} for every issue and pull request that shipped')
    s.add_argument("--no-lint", action="store_true")
    s.add_argument("--dry-run", action="store_true")
    a = p.parse_args()
    DRY = getattr(a, "dry_run", False)
    SOURCE = getattr(a, "source", "main")
    {"list": cmd_list, "take": cmd_take, "ready": cmd_ready, "trailers": cmd_trailers, "released": cmd_released}[a.cmd](a)


if __name__ == "__main__":
    main()
