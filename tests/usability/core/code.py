"""Types a Rust file into the IDE's editor with the keyboard, as a person writes it: line
by line, letting the editor close brackets and indent, moving past what it closed, and
checking the completion popup along the way.

Logged: [complete] when the popup doesn't offer the name being typed (or ranks it low)
after `.`/`::` and two letters, or three letters into a longer name; [fail] when the line,
once typed, isn't what was typed."""
import re, time

IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
# A name being declared can't be offered: after these, or before `:` (a parameter).
DECLARES = re.compile(r"(\b(let|fn|mod|struct|enum|impl|use|for|mut|as|const|static|type|trait)\s+|\|)$")
CLOSERS = ("}", ");", "})", "});", "]", "};", "),", "},")


class CodeTyper:
    def __init__(self, session, path, check=True):
        """`check`: watch the completion popup (Rust files; off for .slint)."""
        self.s, self.r, self.path, self.check = session, session.report, path, check
        self.stats = {"checked": 0, "offered": 0, "low": 0, "missed": []}

    # The editor's state

    def buffer(self):
        """The editor's text (unsaved edits included), without file.read's line numbers."""
        text = self.s.x("file.read", {"path": self.path})["text"]
        return "\n".join(re.sub(r"^ *\d+  ", "", l, count=1) for l in text.split("\n"))

    def cursor(self):
        c = self.s.x("editor.cursor", {})
        return c["line"], c["column"]

    def completions(self):
        """The popup's items as names: `count_words(…)`, `into()`, `assert_eq!(…)`,
        `MatchIndices<…>` and `msgbox::` are count_words, into, assert_eq, MatchIndices
        and msgbox."""
        r = self.s.x("editor.completions", {"limit": 40})
        items = r.get("items", r) if isinstance(r, dict) else r
        labels = [i["label"] if isinstance(i, dict) else i for i in items]
        return [re.sub(r"(!?\(.*\)|<.*>|::)$", "", l).strip() for l in labels]

    def close_popup(self):
        for _ in range(3):
            if not self.completions():
                return
            self.s.press("escape")
            time.sleep(0.15)

    def wait_completions(self, word, wait=4.0):
        t, got = time.time(), []
        while time.time() - t < wait:
            got = self.completions()
            if word in got:
                return got
            time.sleep(0.25)
        return got

    def focus(self, tries=3):
        """Gives the editor the keyboard as a person does, by clicking its text, and
        checks it has it: End moves the cursor. (Keys elsewhere could edit something
        else: the designer deletes its selection on Backspace.)"""
        for _ in range(tries):
            ok, loc = self.s.ide.call("view.locate", {"line": 1})
            if ok:
                px, py = self.s.driver.screen_point(loc, 0.0, 0.5)
                px += 4
                self.s.driver.guard(px, py)
                self.s.driver.click(px, py)
                time.sleep(0.3)
                start = self.cursor()
                self.s.press("end")
                time.sleep(0.2)
                end = self.cursor()
                line = self.buffer().split("\n")[0]
                if end != start or (len(line) == 0 and end == (1, 1)):
                    return True
            time.sleep(0.6)
        self.r.log("fail", f"the editor of {self.path} didn't take the keyboard")
        return False

    # Typing

    @staticmethod
    def in_string_or_comment(text, i):
        before = text[:i]
        return "//" in before or before.count('"') % 2 == 1

    PASTE_OVER = 160  # characters: longer lines (data) are pasted, as a person would

    def type_line(self, text):
        if len(text) > self.PASTE_OVER:
            self.s.driver.paste(text)
            self.pasted = getattr(self, "pasted", 0) + 1
            time.sleep(0.3)
            return
        i = 0
        while i < len(text):
            m = IDENT.match(text, i)
            if not m:
                ch = text[i]
                if ch == "(" and self.completions():
                    # A popup left open would take the key as "accept": close it first,
                    # as a person who didn't want it does.
                    self.close_popup()
                self.s.type_text(ch)
                i += 1
                continue
            word = m.group()
            after_access = i >= 1 and (text[i - 1] == "." or text[max(0, i - 2):i] == "::")
            declaring = bool(DECLARES.search(text[:i])) or text[m.end():m.end() + 1] == ":"
            if self.check and (after_access or len(word) >= 6) and not declaring and not self.in_string_or_comment(text, i):
                k = min(2, len(word) - 1) if after_access else 3
                self.s.type_text(word[:k])
                time.sleep(0.05)
                got = self.wait_completions(word)
                self.stats["checked"] += 1
                typed = f"{text[:i]}{word[:k]}"
                if word in got:
                    self.stats["offered"] += 1
                    rank = got.index(word)
                    if rank > 4:
                        self.stats["low"] += 1
                        self.r.log("complete", f"`{word}` offered but ranked {rank + 1} after `{typed}`")
                elif got:
                    self.stats["missed"].append(word)
                    self.r.log("complete", f"`{word}` not offered after `{typed}` (offered: {got[:6]})")
                else:
                    self.stats["missed"].append(word)
                    self.r.log("complete", f"`{word}` no popup after `{typed}`")
                self.s.type_text(word[k:])
            else:
                self.s.type_text(word)
            i = m.end()

    @staticmethod
    def indent_of(s):
        return len(s) - len(s.lstrip(" "))

    def goto(self, line):
        """The cursor to the start of `line` (1-based): Go to Line (Ctrl+G), as typed."""
        self.close_popup()
        self.s.press("g", "ctrl")
        time.sleep(0.5)
        self.s.type_text(str(line))
        self.s.press("return")
        time.sleep(0.4)
        got, _ = self.cursor()
        if got != line:
            self.r.log("fail", f"Go to Line {line} put the cursor on line {got}")

    def type_lines(self, lines, newline_first=False):
        """Types `lines` at the cursor: each line's text without its indentation (the
        editor indents; Tab and Backspace fix what it guessed), moving past closers the
        editor added after a `{` rather than typing them again. Returns the line the
        first one went on."""
        first = None
        n = 0
        if newline_first:
            self.s.press("return")
            time.sleep(0.12)
        while n < len(lines):
            want = lines[n]
            buf = self.buffer().split("\n")
            line, col = self.cursor()
            first = first or line
            cur = buf[line - 1]
            if want.strip() and cur.strip() == "" and self.indent_of(cur) != self.indent_of(want):
                self.close_popup()
                have, need = self.indent_of(cur), self.indent_of(want)
                key = "tab" if have < need else "delete"
                for _ in range((abs(need - have) + 3) // 4):
                    self.s.press(key)
                    time.sleep(0.08)
            if want.strip():
                self.type_line(want.strip())
            self.close_popup()
            buf = self.buffer().split("\n")
            line, col = self.cursor()
            # Up to the cursor: what follows it is what the editor closed (`{}`).
            if buf[line - 1][:col - 1].rstrip() != want.rstrip():
                self.r.log("fail", f"typed {want.strip()!r}, the line is {buf[line - 1]!r}")
            n += 1
            if n >= len(lines):
                break
            # The next lines may be there already: closers the editor added after `{`.
            while (n < len(lines) and line < len(buf) and buf[line].strip()
                   and buf[line].strip() == lines[n].strip() and lines[n].strip() in CLOSERS):
                self.s.press("down")
                time.sleep(0.08)
                self.s.press("end")
                time.sleep(0.1)
                line += 1
                n += 1
            if n >= len(lines):
                break
            self.s.press("return")
            time.sleep(0.12)
        return first

    def insert_after(self, line, lines):
        """Types `lines` as new lines after `line` (0: at the top). Checks they're there."""
        if not self.focus():
            return False
        if line <= 0:
            self.goto(1)
            self.s.press("home")
            self.s.press("return")
            self.s.press("up")
            start = self.type_lines(lines)
        else:
            self.goto(line)
            self.s.press("end")
            start = self.type_lines(lines, newline_first=True)
        buf = self.buffer().split("\n")
        got = [l.rstrip() for l in buf[start - 1:start - 1 + len(lines)]]
        if got != [l.rstrip() for l in lines]:
            self.r.log("fail", f"inserted after line {line}: {len(lines)} lines aren't what was typed")
            return False
        return True

    def type_file(self, target):
        """Replaces the file's text by typing `target`. Returns whether the buffer ends
        up as the target (trailing spaces aside)."""
        lines = target.rstrip("\n").split("\n")
        if not self.focus():
            return False
        self.s.press("a", "primary")
        self.s.press("delete")
        time.sleep(0.4)
        self.type_lines(lines)
        final = self.buffer()
        same = [l.rstrip() for l in final.rstrip("\n").split("\n")] == [l.rstrip() for l in lines]
        st = self.stats
        self.r.log("info", f"typed {len(lines)} lines; completions checked {st['checked']}, offered "
                           f"{st['offered']} ({st['low']} ranked low), missed {len(st['missed'])}; "
                           f"buffer is the target: {same}")
        if not same:
            self.r.log("fail", "the typed file isn't the target")
        return same
