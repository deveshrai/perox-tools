"""Types a Rust file into the IDE's editor with the keyboard, as a person writes it: line
by line, letting the editor close brackets and indent, moving past what it closed, and
checking the completion popup along the way.

Logged: [complete] when the popup doesn't offer the name being typed (or ranks it low)
after `.`/`::` and two letters, or three letters into a longer name; [fail] when the line,
once typed, isn't what was typed."""
import os, re, time

IDENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
# A name being declared can't be offered: after these, or before `:` (a parameter).
DECLARES = re.compile(r"(\b(let|fn|mod|struct|enum|impl|use|for|mut|as|const|static|type|trait)\s+|\|)$")


def open_string_or_comment(before):
    """Whether Rust text ending at `before` leaves the end in a string, raw string or
    comment (as the editor's rust_open_string_or_comment)."""
    i, n = 0, len(before)
    ident = lambda c: c.isalnum() or c == "_"
    while i < n:
        c = before[i]
        if before.startswith("//", i):
            j = before.find("\n", i)
            if j < 0:
                return True
            i = j + 1
        elif before.startswith("/*", i):
            j = before.find("*/", i + 2)
            if j < 0:
                return True
            i = j + 2
        elif c == "r" and (i == 0 or not ident(before[i - 1]) or (before[i - 1] == "b" and (i < 2 or not ident(before[i - 2])))):
            j = i + 1
            while j < n and before[j] == "#":
                j += 1
            if j < n and before[j] == '"':
                close = '"' + "#" * (j - i - 1)
                k = before.find(close, j + 1)
                if k < 0:
                    return True
                i = k + len(close)
            else:
                i += 1
        elif c == '"':
            j = i + 1
            while True:
                if j >= n:
                    return True
                if before[j] == "\\":
                    j += 2
                elif before[j] == '"':
                    break
                else:
                    j += 1
            i = j + 1
        elif c == "'":
            if i + 1 < n and before[i + 1] == "\\":
                j = before.find("'", i + 2)
                i = (j + 1) if j >= 0 else n
            elif i + 2 < n and before[i + 2] == "'":
                i += 3
            else:
                i += 1
        else:
            i += 1
    return False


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
        """The popup's names once it offers `word` (or after `wait`); how long that took
        goes into the stats."""
        t, got = time.time(), []
        while time.time() - t < wait:
            got = self.completions()
            if word in got:
                self.stats.setdefault("seconds", []).append(round(time.time() - t, 2))
                return got
            time.sleep(0.1)
        return got

    def focus(self, tries=3):
        """Gives the editor the keyboard as a person does, by clicking its text, and
        checks it has it: End moves the cursor. (Keys elsewhere could edit something
        else: the designer deletes its selection on Backspace.)"""
        for _ in range(tries):
            # A line that's in sight: the cursor's, else the first.
            try:
                line, _ = self.cursor()
            except Exception:
                line = 1
            ok, loc = self.s.ide.call("view.locate", {"line": line})
            if not ok:
                line = 1
                ok, loc = self.s.ide.call("view.locate", {"line": 1})
            fx = 0.0
            if not ok:
                # Neither in sight (scrolled to the middle of a long file): a line that
                # is, near the top of the editor's text.
                ok, loc = self.s.ide.call("view.locate", {"what": "panel.editor"})
                fx, line = 0.3, None
            if ok:
                px, py = self.s.driver.screen_point(loc, fx, 0.5 if line else 0.25)
                px += 4
                # Inside the text, clear of the gutter (a click there sets a breakpoint):
                # a long line scrolled sideways starts out of sight to the left.
                pok, panel = self.s.ide.call("view.locate", {"what": "panel.editor"})
                if pok:
                    left, _ = self.s.driver.screen_point(panel, 0.0, 0.5)
                    right, _ = self.s.driver.screen_point(panel, 1.0, 0.5)
                    gutter = (right - left) * 0.08
                    px = min(max(px, left + gutter + 8), right - 12)
                    # A line at the editor's bottom edge lies under the horizontal
                    # scrollbar (thick on a touch screen): the click scrolled instead.
                    # A line above it, as a person clicks one in clear view.
                    _, bottom = self.s.driver.screen_point(panel, 0.5, 1.0)
                    lh = max(self.s.driver.screen_point(loc, 0, 1.0)[1] - self.s.driver.screen_point(loc, 0, 0.0)[1], 8)
                    if line and line > 1 and py > bottom - 2.5 * lh:
                        ok2, up = self.s.ide.call("view.locate", {"line": max(1, line - 3)})
                        if ok2:
                            line = max(1, line - 3)
                            _, py = self.s.driver.screen_point(up, 0.0, 0.5)
                self.s.driver.guard(px, py)
                self.s.driver.click(px, py)
                time.sleep(0.3)
                # Home then End: one of them moves the cursor on any line with text
                # (End alone didn't when the cursor was already at the end).
                self.s.press("home")
                time.sleep(0.15)
                start = self.cursor()
                line = line or start[0]
                self.s.press("end")
                time.sleep(0.2)
                end = self.cursor()
                text = self.buffer().split("\n")[line - 1]
                # It moved, or the line is empty and the click put it there.
                if end != start or (len(text.strip()) == 0 and end[0] == line):
                    return True
            time.sleep(0.6)
        self.r.log("fail", f"the editor of {self.path} didn't take the keyboard")
        if not getattr(self, "shot_focus", False):
            self.shot_focus = True
            self.r.screenshot(self.s, "editor-no-keyboard")
        return False

    # Typing

    def type(self, text):
        """Types `text` into the editor. On Android `adb input` returns before PeroxIDE
        has the keys: wait there until the cursor has moved past them, so what's read
        next (the popup, the line, the cursor) is after them, not before. Reading too
        early made `accept` work out the word's start from the old line and put the
        name in the wrong place."""
        if self.s.driver.name != "android" or not text or "\n" in text:
            self.s.type_text(text)
            return
        try:
            line0, col0 = self.cursor()
        except Exception:
            self.s.type_text(text)
            return
        self.s.type_text(text)
        t = time.time()
        while time.time() - t < 4.0:
            try:
                line, col = self.cursor()
            except Exception:
                return
            # A key that re-indents its line (`}`) moves the cursor left: any move counts.
            if line != line0 or col >= col0 + len(text) or (len(text) == 1 and col != col0):
                return
            time.sleep(0.05)
        self.r.log("warn", f"typing `{text}` hadn't reached the editor after 4 s")

    def in_string_or_comment(self, text, i):
        """Whether position `i` of the line being typed is in a string or comment, the
        file's lines above counted (a raw string over several lines: no completion is
        wanted for the words of its text)."""
        return open_string_or_comment(getattr(self, "_above", "") + text[:i])

    PASTE_OVER = 160
    # Lines of each file typed key by key, with every check (completions, indentation,
    # closers); the rest pasted, as a person pastes code they already have. None: all
    # typed (a sample's full sign-off run). Set by run.py's --type-lines.
    TYPE_LINES = None  # characters: longer lines (data) are pasted, as a person would

    def insert(self, text):
        """`text` at the cursor, as a paste puts it in. On Android PeroxIDE has no
        clipboard yet and adb's `input text` can't type beyond ASCII (`€`): put in
        through the IDE there."""
        if self.s.driver.name != "android":
            self.s.driver.paste(text)
            return
        line, col = self.cursor()
        self.s.x("editor.replace", {"path": self.path, "start_line": line, "start_column": col,
                                    "end_line": line, "end_column": col, "text": text})
        # The cursor after it, as after a paste.
        lines = text.split("\n")
        end_line = line + len(lines) - 1
        end_col = (col if len(lines) == 1 else 1) + len(lines[-1])
        self.s.x("editor.goto_line", {"line": end_line, "column": end_col})

    def type_line(self, text):
        # The file above this line (and its indentation), for in_string_or_comment.
        try:
            line, col = self.cursor()
            buf = self.buffer().split("\n")
            self._above = "\n".join(buf[:line - 1]) + "\n" + buf[line - 1][:col - 1]
        except Exception:
            self._above = ""
        if len(text) > self.PASTE_OVER or (self.s.driver.name == "android" and not text.isascii()):
            self.insert(text)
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
                self.type(ch)
                i += 1
                continue
            word = m.group()
            after_access = i >= 1 and (text[i - 1] == "." or text[max(0, i - 2):i] == "::")
            declaring = bool(DECLARES.search(text[:i])) or text[m.end():m.end() + 1] == ":"
            if self.check and (after_access or len(word) >= 6) and not declaring and not self.in_string_or_comment(text, i):
                k = min(2, len(word) - 1) if after_access else 3
                self.type(word[:k])
                time.sleep(0.05)
                got = self.wait_completions(word)
                self.stats["checked"] += 1
                typed = f"{text[:i]}{word[:k]}"
                if word in got:
                    self.stats["offered"] += 1
                    self.check_popup_place(typed)
                    rank = got.index(word)
                    if rank > 4:
                        self.stats["low"] += 1
                        self.r.log("complete", f"`{word}` offered but ranked {rank + 1} after `{typed}`")
                    elif self.stats["offered"] % 2 == 0:
                        # Taken from the popup, as people mostly do.
                        skip = self.accept(word, k, text, m.end(), rank)
                        if skip is not None:
                            i = m.end() + skip
                            continue
                elif got:
                    self.stats["missed"].append(word)
                    self.r.log("complete", f"`{word}` not offered after `{typed}` (offered: {got[:6]})")
                else:
                    self.stats["missed"].append(word)
                    self.r.log("complete", f"`{word}` no popup after `{typed}`")
                self.type(word[k:])
            else:
                self.type(word)
            i = m.end()

    def check_popup_place(self, typed):
        """The popup is wholly inside the window (not cut off at its right or bottom
        edge, where a person can't see the choices)."""
        ok, r = self.s.ide.call("view.locate", {"what": "editor.completion"})
        if not ok:
            return
        out = r["x"] < 0 or r["y"] < 0 or r["x"] + r["w"] > 1.001 or r["y"] + r["h"] > 1.001
        self.stats["placed"] = self.stats.get("placed", 0) + 1
        if out:
            self.stats["cut_off"] = self.stats.get("cut_off", 0) + 1
            if self.stats["cut_off"] <= 3:
                self.r.log("complete", f"the popup after `{typed[-40:]}` goes past the window's edge "
                                       f"(x {r['x']:.2f}+{r['w']:.2f}, y {r['y']:.2f}+{r['h']:.2f})")
                self.r.screenshot(self.s, "popup-cut-off")

    def selection(self):
        r = self.s.x("editor.cursor", {})
        return r.get("selection") or ""

    def line_and_col(self):
        line, col = self.cursor()
        return self.buffer().split("\n")[line - 1], col

    def accept(self, word, k, text, end, rank):
        """Takes `word` from the popup: arrows down to it, Tab. Then checks what went in
        (`word`, maybe with `()` or `(` the code goes on with) and returns how many of
        the target's characters after `word` that covers; None (after putting things
        back) when it put in something else."""
        cur0, col0 = self.line_and_col()
        start = col0 - 1 - k  # the word's start in the line (0-based)
        tail0 = cur0[col0 - 1:]
        for _ in range(rank):
            self.s.press("down")
            time.sleep(0.05)
        # The list can change under the arrows (more results arriving): Tab only on
        # the name, as a person looks before taking it.
        for _ in range(6):
            items = self.s.x("editor.completions", {"limit": 40})
            items = items.get("items", items) if isinstance(items, dict) else items
            labels = [re.sub(r"(!?\(.*\)|<.*>|::)$", "", i["label"]).strip() for i in items]
            sel = next((n for n, i in enumerate(items) if i.get("selected")), None)
            if sel is None or word not in labels:
                break
            want = labels.index(word)
            if sel == want:
                break
            self.stats["moved"] = self.stats.get("moved", 0) + 1
            self.s.press("down" if want > sel else "up")
            time.sleep(0.08)
        else:
            sel = None
        if sel is None or word not in labels or labels[sel] != word:
            self.r.log("complete", f"`{word}` couldn't be selected in the popup (the list kept changing)")
            self.close_popup()
            self.type(word[k:])
            return 0
        self.s.press("tab")
        time.sleep(0.4)
        cur, col = self.line_and_col()
        got = cur[start:col - 1]
        tail = cur[col - 1:]
        rest = text[end:]
        self.stats["accepted"] = self.stats.get("accepted", 0) + 1
        if got == word and tail == tail0:
            return 0
        # More than the name, which the code goes on with anyway (`struct ` for the
        # keyword, `new()` for a call without arguments).
        extra = got[len(word):]
        if got.startswith(word) and tail == tail0 and rest.startswith(extra):
            return len(extra)
        # A call: `word()` with the cursor after it (no arguments), or `word(` with the
        # cursor inside and `)` ahead.
        # A call or a generic type: rust-analyzer's snippet, `count_words(text,
        # skip_numbers)` with the first placeholder selected (typing replaces it, Tab
        # goes to the next). What matters is that it's selected; the snippet is then
        # undone and the code typed as written.
        opener = got[len(word):len(word) + 1]
        if got.startswith(word) and opener in ("(", "<") and rest.startswith(opener):
            placeholder = got[len(word) + 1:]
            self.stats["snippets"] = self.stats.get("snippets", 0) + 1
            if placeholder and self.selection() != placeholder:
                self.r.log("complete", f"accepting `{word}` put in `{got}`, its placeholder `{placeholder}` "
                                       f"not selected: what's typed next goes after it")
                self.stats.setdefault("accept_wrong", []).append(word)
            self.s.press("z", "primary")
            time.sleep(0.4)
            cur, col = self.line_and_col()
            if (cur, col) != (cur0, col0):
                self.r.log("fail", f"Undo after accepting `{word}` left `{cur.strip()[:80]}` (col {col}), "
                                   f"not `{cur0.strip()[:80]}` (col {col0})")
            self.type(word[k:])
            return 0
        for extra, closer in (("()", ""), ("(", ")"), ("!()", ""), ("!(", ")")):
            if got == word + extra and tail == closer + tail0 and rest.startswith(extra):
                return len(extra)
        self.r.log("complete", f"accepting `{word}` put in `{got}`, then `{tail[:20]}` (the code goes on `{rest[:20]}`)")
        self.stats.setdefault("accept_wrong", []).append(word)
        # Back to how it was, with Undo, as a person does.
        self.s.press("z", "primary")
        time.sleep(0.4)
        cur, col = self.line_and_col()
        if (cur, col) != (cur0, col0):
            self.r.log("fail", f"Undo after accepting `{word}` left `{cur.strip()[:80]}` (col {col}), "
                               f"not `{cur0.strip()[:80]}` (col {col0})")
        self.type(word[k:])
        return 0

    @staticmethod
    def closes_with(have, want):
        """Whether the line the editor added (`}`, `)`, `]`, or a run of them) is the
        start of the line the code wants there (`}`, `};`, `});`)."""
        return bool(have) and all(c in ")]}" for c in have) and want.startswith(have)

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
            # Progress now and then: a file of data (strings) has nothing else to log,
            # and a watcher took its quiet for a hang.
            if n and n % 50 == 0 and n != getattr(self, "_progress", -1):
                self._progress = n
                self.r.log("info", f"typing {self.path}: line {n} of {len(lines)}")
            buf = self.buffer().split("\n")
            line, col = self.cursor()
            first = first or line
            cur = buf[line - 1]
            # Nothing typed on the line yet (what's after the cursor, a closer the editor
            # carried down from `(self.beans|)`, doesn't count): its indentation is fixed.
            before = cur[:col - 1]
            if want.strip() and before.strip() == "" and self.indent_of(before) != self.indent_of(want):
                self.close_popup()
                have, need = self.indent_of(cur), self.indent_of(want)
                # Tab and Backspace go by tab stops: to the stop at or below `need`; an
                # alignment past it (27 under `json!({`) is made up by spaces below.
                stop = need - need % 4
                key = "tab" if have < stop else "delete"
                for attempt in range(2 if have != stop else 0):
                    for _ in range((abs(stop - have) + 3) // 4):
                        self.s.press(key)
                        time.sleep(0.08)
                    # Before the cursor only: closers the editor carried down (`})`) sit
                    # after it.
                    line_now, c = self.line_and_col()
                    now = line_now[:c - 1]
                    if self.indent_of(now) == stop or now.strip():
                        break
                    # The keys didn't indent: what took them (a popup?).
                    popup = self.completions()
                    self.r.log("warn", f"{key} on line {line} left it indented {self.indent_of(now)}, "
                                       f"not {stop} (popup: {popup[:5] if popup else 'closed'}); "
                                       + ("trying again" if attempt == 0 else "leaving it"))
                    self.close_popup()
                    have = self.indent_of(now)
                    key = "tab" if have < stop else "delete"
                # An alignment that isn't a multiple of 4 (27 spaces under `json!({`): the
                # rest by single spaces, as a person lines it up (Backspace may take a
                # whole tab stop; spaces then make up the difference).
                for _ in range(8):
                    line_now, c = self.line_and_col()
                    now = line_now[:c - 1]
                    if now.strip() or self.indent_of(now) == need:
                        break
                    self.s.press("space" if self.indent_of(now) < need else "delete")
                    time.sleep(0.06)
            if want.strip():
                self.type_line(want.strip())
            self.close_popup()
            buf = self.buffer().split("\n")
            line, col = self.cursor()
            # Up to the cursor: what follows it is what the editor closed (`{}`).
            # (The whole line as wanted is right too: the cursor can stop before an
            # editor-closed `}` it typed over.)
            if (buf[line - 1][:col - 1].rstrip() != want.rstrip()
                    and buf[line - 1].rstrip() != want.rstrip()):
                self.r.log("fail", f"typed {want.strip()!r}, the line is {buf[line - 1]!r}")
                self.misses = getattr(self, "misses", 0) + 1
                if self.misses == 1:
                    # What was sent just before, and how the window looked.
                    self.r.log("info", "last inputs: " + " | ".join(self.s.history))
                    self.r.screenshot(self.s, "line-missed")
                # Anything open (a menu, a popup) closed, and the keyboard back in the
                # editor, before the next line: not typing on into nothing.
                self.s.press("escape")
                time.sleep(0.2)
                if not self.focus():
                    raise RuntimeError(f"the editor of {self.path} lost the keyboard and didn't take it back")
                buf = self.buffer().split("\n")
                line, col = self.cursor()
            n += 1
            if n >= len(lines):
                break
            # The next lines may be there already: closers the editor added after `{`.
            while (n < len(lines) and line < len(buf) and buf[line].strip()
                   and self.closes_with(buf[line].strip(), lines[n].strip())):
                # Down onto the editor's closer, checked: a lost Down (seen on Windows)
                # typed the rest of the file above the closer, leaving it at the end.
                for attempt in range(3):
                    # A completion popup that opened late (after `s`) takes Down for
                    # itself: closed first.
                    self.close_popup()
                    self.s.press("down")
                    time.sleep(0.08 + 0.15 * attempt)
                    got, _ = self.cursor()
                    if got == line + 1:
                        break
                    if got > line + 1:
                        self.r.log("fail", f"Down went from line {line} to {got}, not onto the closer")
                        break
                    self.r.log("warn", f"Down didn't move the cursor onto the closer on line {line + 1} (try {attempt + 1})")
                have, need = self.indent_of(buf[line]), self.indent_of(lines[n])
                if have != need:
                    # The editor put its closer at another depth: noted, and put right
                    # by hand (Home goes to the text's start; Backspace or Tab there).
                    self.r.log("warn", f"the editor's closer `{lines[n].strip()}` on line {line + 1} is "
                                       f"indented {have}, the code wants {need} (after `{lines[n - 1].strip()[:50]}`)")
                    self.s.press("home")
                    time.sleep(0.08)
                    key = "tab" if have < need else "delete"
                    for _ in range((abs(need - have) + 3) // 4):
                        self.s.press(key)
                        time.sleep(0.08)
                self.s.press("end")
                time.sleep(0.1)
                # The rest of the line after the editor's closer (`;` of `};`).
                rest = lines[n].strip()[len(buf[line].strip()):]
                if rest:
                    self.type_line(rest)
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
        limit = self.TYPE_LINES
        if limit and len(lines) > limit:
            self.type_lines(lines[:limit])
            # The rest pasted after it: past whatever the editor carried down.
            self.close_popup()
            rest = "\n" + "\n".join(lines[limit:])
            if self.s.driver.name == "android":
                # No clipboard in PeroxIDE on Android yet (its "paste" types, and each
                # line's indentation then adds to the editor's): put in as a paste does,
                # through the IDE, from the typed line's end to the file's.
                buf = self.buffer().split("\n")
                self.s.x("editor.replace", {"path": self.path, "start_line": limit,
                                            "start_column": len(buf[limit - 1]) + 1,
                                            "end_line": len(buf), "end_column": len(buf[-1]) + 1,
                                            "text": rest})
            else:
                # From the cursor to the file's end selected first (Ctrl/Cmd+Shift+End):
                # the closers the editor carried down after the cursor (`}` after `{`)
                # would otherwise stay, doubled by the pasted rest's own.
                # From where the typing stopped, not the line's end: a `}` the editor
                # closed on the same line (`-> String {}`) is after the cursor too.
                self.s.press("end", "shift", "primary")
                time.sleep(0.2)
                self.s.driver.paste(rest)
            time.sleep(1.0)
            self.r.log("info", f"typed {limit} of {len(lines)} lines; pasted the rest")
        else:
            self.type_lines(lines)
        final = self.buffer()
        got = [l.rstrip() for l in final.rstrip("\n").split("\n")]
        want = [l.rstrip() for l in lines]
        # Closers the editor carried down (`Ok(t.rows` + Enter takes its `)` along) that
        # end up past the last line: a person deletes them when done, as here. Only
        # when all else is the target and the rest is nothing but closers.
        extra = got[len(want):]
        if (extra and got[:len(want)] == want
                and all(re.fullmatch(r"[\s)\]};,]*", l) for l in extra)):
            self.goto(len(want))
            self.s.press("end")
            for _ in extra:
                self.s.press("down", "shift")
            self.s.press("end", "shift")
            self.s.press("delete")
            time.sleep(0.3)
            self.r.log("info", f"deleted {len(extra)} lines of closers the editor carried past the end")
            final = self.buffer()
            got = [l.rstrip() for l in final.rstrip("\n").split("\n")]
        same = got == want
        st = self.stats
        secs = sorted(st.get("seconds", []))
        timing = (f"; offered within {secs[len(secs) // 2]:.1f}s typically, {secs[-1]:.1f}s at worst"
                  if secs else "")
        self.r.log("info", f"typed {len(lines)} lines; completions checked {st['checked']}, offered "
                           f"{st['offered']} ({st['low']} ranked low), missed {len(st['missed'])}; "
                           f"accepted from the popup {st.get('accepted', 0)} "
                           f"({st.get('snippets', 0)} call snippets, {len(st.get('accept_wrong', []))} put in "
                           f"something else){timing}; "
                           f"popup past the window's edge {st.get('cut_off', 0)} of {st.get('placed', 0)}; "
                           f"buffer is the target: {same}")
        slow = [x for x in secs if x > 1.5]
        if slow:
            self.r.log("warn", f"the popup took over 1.5s to offer the name {len(slow)} times")
        if not same:
            self.r.log("fail", "the typed file isn't the target")
            # Where: the first lines that differ, and the whole diff beside the results.
            import difflib
            diff = list(difflib.unified_diff(want, got, "target", "typed", lineterm="", n=1))
            for l in diff[2:14]:
                self.r.log("info", f"  {l[:200]}")
            name = os.path.basename(self.path).replace(".", "-")
            try:
                with open(os.path.join(self.r.dir, f"typed-{name}.diff"), "w", encoding="utf-8") as f:
                    f.write("\n".join(diff) + "\n")
            except OSError:
                pass
        return same
