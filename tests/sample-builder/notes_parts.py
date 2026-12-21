"""Notes Vault: the reusable parts (ui/parts/*.slint), made in the designer."""
from builder import W, q, part

INK = "#1c1917"
MUTED = "#78716c"
LINE = "#e7e5e4"
ACCENT = "#d97706"
SOFT = "#fef3c7"


def build_parts(ide, ui_dir):
    p = lambda name: f"{ui_dir}/parts/{name}.slint"

    # ActionButton: the app's button.
    f = part(ide, p("action_button"))
    f.prop("text", "string", q("Save"), "in")
    f.prop("icon", "image", None, "in")
    f.prop("primary", "bool", "false", "in")
    f.prop("danger", "bool", "false", "in")
    f.prop("enabled", "bool", "true", "in")
    f.callback("clicked")
    tint = f"!root.enabled ? #a8a29e : root.primary ? #ffffff : root.danger ? #dc2626 : {INK}"
    f.add("#", W("HorizontalLayout", padding_left='root.text == "" ? 9px : 13px',
                 padding_right='root.text == "" ? 9px : 15px', spacing="7px", alignment="center")[
        W("Image", header="if root.icon.width > 0", source="root.icon", colorize=tint, width="16px",
          height="16px", y="(parent.height - self.height) / 2"),
        W("Text", header='if root.text != ""', text="root.text", font_size="13px", font_weight="600",
          color=tint, vertical_alignment="center"),
    ])
    f.add("#", W("TouchArea", "btn_area", enabled="root.enabled", mouse_cursor="pointer",
                 on={"clicked": "root.clicked();"}))
    f.root(height="34px", min_width="34px", border_radius="8px",
           background=f"!root.enabled ? #f5f5f4 : root.primary ? (btn_area.pressed ? #92400e : btn_area.has-hover ? #b45309 : {ACCENT}) : btn_area.pressed ? #e7e5e4 : btn_area.has-hover ? (root.danger ? #fef2f2 : #f5f5f4) : #ffffff",
           border_width="root.primary ? 0px : 1px", border_color="root.danger ? #fecaca : " + LINE,
           accessible_role="button", accessible_label="root.text")
    f.save()

    # Chip: a choice or a tag.
    f = part(ide, p("chip"))
    f.prop("text", "string", q("All"), "in")
    f.prop("selected", "bool", "false", "in")
    f.callback("clicked")
    f.add("#", W("HorizontalLayout", padding_left="11px", padding_right="11px")[
        W("Text", text="root.text", font_size="12px", font_weight="600",
          color="root.selected ? #92400e : #57534e", vertical_alignment="center"),
    ])
    f.add("#", W("TouchArea", "chip_area", mouse_cursor="pointer", on={"clicked": "root.clicked();"}))
    f.root(height="28px", border_radius="14px",
           background=f"root.selected ? {SOFT} : chip_area.has-hover ? #f5f5f4 : #ffffff",
           border_width="1px", border_color=f"root.selected ? #fcd34d : {LINE}")
    f.save()

    # NoteRow: a note in the list: its title, a line of it (or where the search found it), when.
    f = part(ide, p("note_row"))
    f.struct("NoteItem", [("id", "int"), ("title", "string"), ("detail", "styled-text"), ("meta", "string"),
                          ("selected", "bool")])
    f.prop("note", "NoteItem", '{ id: 1, title: "Website relaunch", detail: @markdown("Launch on **January 12**; the pricing page needs copy."), meta: "Projects · today · #work" }', "in")
    f.callback("clicked", [("id", "int")])
    f.add("#", W("TouchArea", "row_area", mouse_cursor="pointer", on={"clicked": "root.clicked(root.note.id);"}))
    f.add("#", W("VerticalLayout", padding="12px", padding_left="14px", spacing="3px")[
        W("Text", text="root.note.title", font_size="14px", font_weight="600", color=INK, overflow="elide"),
        W("StyledText", text="root.note.detail", default_font_size="12px", default_color="#57534e",
          max_lines="2", link_color=ACCENT),
        W("Text", text="root.note.meta", font_size="11px", color="#a8a29e", overflow="elide"),
    ])
    f.root(border_radius="10px", background=f"root.note.selected ? {SOFT} : row_area.has-hover ? #f5f5f4 : transparent")
    f.save()

    # MdBlock: one block of a note as it reads: a paragraph, a heading, a list item, a task,
    # code, a quote or a rule. Its text is Markdown, styled.
    f = part(ide, p("md_block"))
    f.struct("Block", [("kind", "int"), ("text", "styled-text"), ("code", "string"), ("done", "bool"),
                       ("line", "int"), ("depth", "int"), ("mark", "string")])
    f.prop("block", "Block", '{ kind: 5, text: @markdown("Write the **launch** post"), line: 4, mark: "" }', "in")
    f.prop("size", "length", "15px", "in")
    f.callback("link", [("target", "string")])
    f.callback("toggle", [("line", "int")])

    def styled(**extra):
        props = dict(text="root.block.text", default_color=INK, link_color=ACCENT, selectable="true",
                     on={"link-clicked(link)": "root.link(link);"})
        props.update(extra)
        on = props.pop("on")
        return W("StyledText", on=on, **props)

    k = "root.block.kind"
    f.add("#", W("VerticalLayout", "flow", padding_top=f"{k} == 1 ? 18px : {k} == 2 ? 14px : {k} == 3 ? 10px : 4px",
                 padding_bottom="4px")[
        W("VerticalLayout", header=f"if {k} == 0")[styled(default_font_size="root.size")],
        W("VerticalLayout", header=f"if {k} >= 1 && {k} <= 3", spacing="6px")[
            styled(default_font_size=f"root.size * ({k} == 1 ? 1.7 : {k} == 2 ? 1.35 : 1.15)"),
            W("Rectangle", header=f"if {k} == 1", height="1px", background=LINE),
        ],
        W("HorizontalLayout", header=f"if {k} == 4", padding_left="root.block.depth * 20px", spacing="6px")[
            W("Text", text="root.block.mark", font_size="root.size", color=ACCENT, width="18px",
              horizontal_alignment="right"),
            styled(default_font_size="root.size"),
        ],
        W("HorizontalLayout", header=f"if {k} == 5", padding_left="root.block.depth * 20px", spacing="10px")[
            W("Rectangle", "check", width="18px", height="18px", border_radius="5px", y="2px",
              background=f"root.block.done ? {ACCENT} : #ffffff", border_width="root.block.done ? 0px : 1.5px",
              border_color="#a8a29e")[
                W("Text", header="if root.block.done", text=q("✓"), color="#ffffff", font_size="12px",
                  font_weight="700", x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"),
                W("TouchArea", mouse_cursor="pointer", on={"clicked": "root.toggle(root.block.line);"}),
            ],
            styled(default_font_size="root.size", default_color=f"root.block.done ? {MUTED} : {INK}"),
        ],
        W("Rectangle", header=f"if {k} == 6", background="#f5f5f4", border_radius="8px", border_width="1px",
          border_color=LINE)[
            W("VerticalLayout", padding="12px")[
                W("Text", text="root.block.code", font_family=q("monospace"), font_size="root.size * 0.86",
                  color="#44403c", wrap="word-wrap"),
            ],
        ],
        W("HorizontalLayout", header=f"if {k} == 7", spacing="12px")[
            W("Rectangle", width="3px", border_radius="2px", background="#fcd34d"),
            styled(default_font_size="root.size", default_color="#57534e"),
        ],
        W("VerticalLayout", header=f"if {k} == 8", padding_top="8px", padding_bottom="8px")[
            W("Rectangle", height="1px", background=LINE),
        ],
    ])
    f.save()
