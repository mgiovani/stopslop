SCOPES = ("line", "comment", "file-first-line", "last-block", "file")
FIRST_LINES = 3
LINE_COMMENT = {"python": "#", "go": "//", "rust": "//", "typescript": "//", "tsx": "//"}
CODE_LANGS = tuple(LINE_COMMENT)


def blank_strings(text, lang):
    # shortcut: no raw strings; tree-sitter if needed
    marker = LINE_COMMENT.get(lang)
    block = marker == "//"
    out, quote, i = [], None, 0
    triple = lang == "python"
    in_line_comment = in_block_comment = False
    while i < len(text):
        ch = text[i]
        if in_line_comment:
            if ch == "\n":
                in_line_comment = False
            out.append(ch)
            i += 1
            continue
        if in_block_comment:
            if text.startswith("*/", i):
                out.append("*/")
                i += 2
                in_block_comment = False
            else:
                out.append(ch)
                i += 1
            continue
        if quote:
            if ch == "\\" and i + 1 < len(text):
                out.append("  " if text[i + 1] != "\n" else " \n")
                i += 2
                continue
            if text.startswith(quote, i):
                out.append(" " * len(quote))
                i += len(quote)
                quote = None
                continue
            out.append("\n" if ch == "\n" else " ")
            i += 1
            continue
        if marker and text.startswith(marker, i):
            in_line_comment = True
            out.append(marker)
            i += len(marker)
            continue
        if block and text.startswith("/*", i):
            in_block_comment = True
            out.append("/*")
            i += 2
            continue
        if triple and (text.startswith('"""', i) or text.startswith("'''", i)):
            quote = text[i:i + 3]
            out.append("   ")
            i += 3
            continue
        if ch in "\"'" or (ch == "`" and lang in ("go", "typescript", "tsx")):
            quote = ch
            out.append(" ")
            i += 1
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def comment_lines(text, lang):
    marker = LINE_COMMENT.get(lang)
    if marker is None:
        return []
    blanked = blank_strings(text, lang).split("\n")
    out, in_block = [], False
    for n, raw in enumerate(blanked, 1):
        line = raw
        if in_block:
            end = line.find("*/")
            body = line if end < 0 else line[:end]
            out.append((n, body.lstrip().lstrip("*").strip()))
            if end >= 0:
                line, in_block = line[end + 2:], False
            else:
                continue
        while lang != "python" and "/*" in line:
            start = line.index("/*")
            end = line.find("*/", start + 2)
            body = line[start + 2:] if end < 0 else line[start + 2:end]
            out.append((n, body.lstrip().lstrip("*").strip()))
            if end < 0:
                in_block = True
                line = ""
                break
            line = line[:start] + line[end + 2:]
        at = line.find(marker)
        if at >= 0:
            out.append((n, line[at + len(marker):].strip()))
    return [(n, body) for n, body in out if body]


def paragraph_blocks(text):
    blocks, current, start = [], [], 1
    for n, line in enumerate(text.split("\n"), 1):
        if line.strip():
            if not current:
                start = n
            current.append(line)
            continue
        if current:
            blocks.append((start, "\n".join(current)))
            current = []
    if current:
        blocks.append((start, "\n".join(current)))
    return blocks


def scope_lines(text, lang, scope):
    if scope == "comment":
        return comment_lines(text, lang)
    lines = [(n, line) for n, line in enumerate(text.split("\n"), 1) if line.strip()]
    if scope == "line":
        return lines
    if scope == "file-first-line":
        return lines[:FIRST_LINES]
    if scope == "last-block":
        blocks = paragraph_blocks(text)
        return [blocks[-1]] if blocks else []
    if scope == "file":
        return [(len(lines), f"{len(lines)} lines")]
    raise SystemExit(f"unknown scope {scope!r}; expected one of {SCOPES}")
