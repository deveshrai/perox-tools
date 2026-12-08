"""Team Kanban: the reusable parts (ui/parts/*.slint), made in the designer."""
from builder import W, q, part

INK = "#0f172a"
MUTED = "#64748b"
LINE = "#e2e8f0"
ACCENT = "#7c3aed"
COL_BG = "#eef0f6"

# The board's fixed geometry: the drop position is worked out from it.
COL_W = 300
COL_GAP = 16
CARD_H = 112
CARD_GAP = 8
HEAD_H = 44
COL_PAD = 10

# What the designer shows before there's data.
SAMPLE_COLUMNS = '[{ id: 1, name: "To do", count: "2", cards: [{ id: 1, title: "Write the release notes", tags: [{ name: "Docs", color: #10b981 }], due: "Dec 10", due_tint: #dc2626, initials: "LP", person: #f59e0b }, { id: 2, title: "Design the onboarding screens", tags: [{ name: "Design", color: #ec4899 }], checklist: "2/5", has_notes: true, initials: "DR", person: #0ea5e9 }] }, { id: 2, name: "Doing", count: "1 / 3", cards: [{ id: 3, title: "Checkout API", tags: [{ name: "Backend", color: #6366f1 }], due: "Dec 14", due_tint: #64748b, checklist: "4/6" }] }, { id: 3, name: "Done", count: "1", cards: [{ id: 4, title: "Set up CI", done: true, tags: [{ name: "Ops", color: #64748b }] }] }]'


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
    tint = f"!root.enabled ? #94a3b8 : root.primary ? #ffffff : root.danger ? #dc2626 : {INK}"
    f.add("#", W("HorizontalLayout", padding_left='root.text == "" ? 10px : 14px',
                 padding_right='root.text == "" ? 10px : 16px', spacing="8px", alignment="center")[
        W("Image", header="if root.icon.width > 0", source="root.icon", colorize=tint, width="16px",
          height="16px", y="(parent.height - self.height) / 2"),
        W("Text", header='if root.text != ""', text="root.text", font_size="13px", font_weight="600",
          color=tint, vertical_alignment="center"),
    ])
    f.add("#", W("TouchArea", "btn_area", enabled="root.enabled", mouse_cursor="pointer",
                 on={"clicked": "root.clicked();"}))
    f.root(height="36px", min_width="36px", border_radius="9px",
           background=f"!root.enabled ? #f1f5f9 : root.primary ? (btn_area.pressed ? #5b21b6 : btn_area.has-hover ? #6d28d9 : {ACCENT}) : btn_area.pressed ? #e2e8f0 : btn_area.has-hover ? (root.danger ? #fef2f2 : #f1f5f9) : #ffffff",
           border_width="root.primary ? 0px : 1px", border_color="root.danger ? #fecaca : " + LINE,
           accessible_role="button", accessible_label="root.text")
    f.save()

    # Avatar: a person's initials in their colour.
    f = part(ide, p("avatar"))
    f.prop("initials", "string", q("DR"), "in")
    f.prop("tint", "color", "#0ea5e9", "in")
    f.prop("size", "length", "26px", "in")
    f.root(width="root.size", height="root.size", border_radius="root.size / 2", background="root.tint",
           border_width="2px", border_color="#ffffff")
    f.add("#", W("Text", text="root.initials", color="#ffffff", font_size="root.size * 0.4", font_weight="700",
                 x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"))
    f.save()

    # Chip: a choice, a filter, a label to toggle.
    f = part(ide, p("chip"))
    f.prop("text", "string", q("All"), "in")
    f.prop("selected", "bool", "false", "in")
    f.prop("tint", "color", INK, "in")
    f.callback("clicked")
    f.add("#", W("HorizontalLayout", padding_left="12px", padding_right="12px", spacing="6px")[
        W("Text", text="root.text", font_size="13px", font_weight="600",
          color="root.selected ? #ffffff : root.tint", vertical_alignment="center"),
    ])
    f.add("#", W("TouchArea", "chip_area", mouse_cursor="pointer", on={"clicked": "root.clicked();"}))
    f.root(height="30px", border_radius="15px",
           background="root.selected ? root.tint : chip_area.has-hover ? root.tint.transparentize(88%) : #ffffff",
           border_width="1px", border_color=f"root.selected ? root.tint : {LINE}")
    f.save()

    # Field: a label over what's put in it.
    f = part(ide, p("field"))
    f.prop("label", "string", q("Name"), "in")
    f.add("#", W("VerticalLayout", spacing="6px")[
        W("Text", text="root.label", font_size="12px", font_weight="600", color="#475569"),
        W("@children"),
    ])
    f.save()

    # KanbanCard: a card on the board; pressed and moved, it's dragged.
    f = part(ide, p("kanban_card"))
    f.struct("Tag", [("name", "string"), ("color", "color")])
    f.struct("CardData", [("id", "int"), ("title", "string"), ("tags", "[Tag]"), ("due", "string"),
                          ("due_tint", "color"), ("checklist", "string"), ("done", "bool"),
                          ("has_notes", "bool"), ("initials", "string"), ("person", "color")])
    f.prop("card", "CardData", '{ id: 1, title: "Design the onboarding screens", tags: [{ name: "Design", color: #ec4899 }, { name: "Mobile", color: #0ea5e9 }], due: "Dec 12", due_tint: #d97706, checklist: "2/5", has_notes: true, initials: "DR", person: #0ea5e9 }', "in")
    f.prop("dim", "bool", "false", "in")
    f.prop("draggable", "bool", "true", "in")
    f.prop("pressed_x", "length", "0px", "private")
    f.prop("pressed_y", "length", "0px", "private")
    f.prop("dragging", "bool", "false", "private")
    f.callback("clicked", [("id", "int")])
    f.callback("drag-start", [("id", "int"), ("x", "length"), ("y", "length")])
    f.callback("drag-move", [("x", "length"), ("y", "length")])
    f.callback("drag-end")
    f.add("#", W("VerticalLayout", padding="12px", spacing="8px")[
        W("HorizontalLayout", "tag_row", spacing="6px", alignment="start", height="8px")[
            W("Rectangle", header="for tag in root.card.tags", width="34px", height="6px", border_radius="3px",
              background="tag.color"),
        ],
        W("Text", "title", text="root.card.title", font_size="14px", font_weight="600",
          color=f"root.card.done ? {MUTED} : {INK}", wrap="word-wrap", overflow="elide", vertical_stretch="1"),
        W("HorizontalLayout", "foot", spacing="10px", height="26px")[
            W("Rectangle", header='if root.card.due != ""', border_radius="6px",
              background="root.card.due_tint.transparentize(88%)")[
                W("HorizontalLayout", padding_left="7px", padding_right="7px")[
                    W("Text", text="root.card.due", font_size="11px", font_weight="600", color="root.card.due_tint",
                      vertical_alignment="center"),
                ],
            ],
            W("Text", header='if root.card.checklist != ""', text='"✓ " + root.card.checklist', font_size="11px",
              font_weight="600", color=MUTED, vertical_alignment="center"),
            W("Text", header="if root.card.has_notes", text=q("≡"), font_size="14px", color=MUTED,
              vertical_alignment="center"),
            W("Rectangle", horizontal_stretch="1"),
            W("Avatar", header='if root.card.initials != ""', initials="root.card.initials", tint="root.card.person",
              size="26px"),
        ],
    ])
    f.add("#", W("TouchArea", "card_area", mouse_cursor="root.draggable ? MouseCursor.grab : MouseCursor.pointer",
                 on={
                     "pointer-event(event)":
                         'if event.kind == PointerEventKind.down { root.pressed-x = self.mouse-x; root.pressed-y = self.mouse-y; } '
                         'else if event.kind == PointerEventKind.up && root.dragging { root.dragging = false; root.drag-end(); }',
                     "moved":
                         'if root.dragging { root.drag-move(self.absolute-position.x + self.mouse-x, self.absolute-position.y + self.mouse-y); } '
                         'else if root.draggable && self.pressed && (abs(self.mouse-x - root.pressed-x) > 6px || abs(self.mouse-y - root.pressed-y) > 6px) '
                         '{ root.dragging = true; root.drag-start(root.card.id, self.absolute-position.x + self.mouse-x, self.absolute-position.y + self.mouse-y); }',
                     "clicked": "if !root.dragging { root.clicked(root.card.id); }",
                 }))
    f.root(height=f"{CARD_H}px", border_radius="10px", background="#ffffff", border_width="1px",
           border_color=f"card_area.has-hover ? #c4b5fd : {LINE}", opacity="root.dim ? 0.35 : 1",
           drop_shadow_blur="card_area.has-hover ? 8px : 2px", drop_shadow_color="#0f172a14",
           drop_shadow_offset_y="1px", accessible_role="button", accessible_label="root.card.title")
    f.save()

    # BoardView: the columns side by side (one at a time on a phone), cards dragged between them.
    stride = COL_W + COL_GAP
    row = CARD_H + CARD_GAP
    first = COL_PAD + HEAD_H + CARD_GAP  # the first card's top, inside a column
    f = part(ide, p("board_view"))
    f.struct("Column", [("id", "int"), ("name", "string"), ("count", "string"), ("over", "bool"),
                        ("cards", "[CardData]")])
    f.prop("columns", "[Column]", SAMPLE_COLUMNS, "in")
    f.prop("compact", "bool", "false", "in")
    f.prop("current", "int", "0", "in-out")
    f.prop("add_icon", "image", None, "in")
    f.prop("drag_id", "int", "-1", "private")
    f.prop("drag_title", "string", q(""), "private")
    f.prop("drag_x", "length", "0px", "private")
    f.prop("drag_y", "length", "0px", "private")
    f.prop("grab_dx", "length", "0px", "private")
    f.prop("grab_dy", "length", "0px", "private")
    f.prop("scroll_x", "length", "0px", "private")
    f.prop("scroll_y", "length", "0px", "private")
    f.prop("target_col", "int",
           f"max(0, min(root.columns.length - 1, floor((root.drag-x - root.absolute-position.x - root.scroll-x) / {stride}px)))",
           "out")
    f.prop("target_index", "int",
           f"max(0, min(root.columns[root.target-col].cards.length, floor((root.drag-y - root.absolute-position.y - root.scroll-y - {first}px + {row // 2 + 6}px) / {row}px)))",
           "out")
    f.callback("card-clicked", [("id", "int")])
    f.callback("card-moved", [("id", "int"), ("column", "int"), ("index", "int")])
    f.callback("add-card", [("column", "int")])
    f.callback("column-clicked", [("column", "int")])

    def column(index_expr, col, width, draggable):
        return W("Rectangle", background=COL_BG, border_radius="14px", width=width)[
            W("VerticalLayout", padding=f"{COL_PAD}px", spacing=f"{CARD_GAP}px", alignment="start")[
                W("HorizontalLayout", height=f"{HEAD_H}px", padding_left="6px", spacing="8px")[
                    W("Text", text=f"{col}.name", font_size="14px", font_weight="700", color=INK,
                      vertical_alignment="center", overflow="elide"),
                    W("Rectangle", border_radius="9px", height="20px", y="(parent.height - self.height) / 2",
                      background=f"{col}.over ? #fee2e2 : #e2e8f0")[
                        W("HorizontalLayout", padding_left="7px", padding_right="7px")[
                            W("Text", text=f"{col}.count", font_size="11px", font_weight="700",
                              color=f"{col}.over ? #dc2626 : {MUTED}", vertical_alignment="center"),
                        ],
                    ],
                    W("Rectangle", horizontal_stretch="1"),
                    W("Rectangle", width="32px", height="32px", border_radius="8px",
                      y="(parent.height - self.height) / 2", background="transparent")[
                        W("Text", text=q("⋯"), font_size="18px", color=MUTED, x="(parent.width - self.width) / 2",
                          y="(parent.height - self.height) / 2"),
                        W("TouchArea", mouse_cursor="pointer", on={"clicked": f"root.column-clicked({col}.id);"}),
                    ],
                ],
                W("KanbanCard", header=f"for card in {col}.cards", card="card", dim="card.id == root.drag-id",
                  draggable=draggable,
                  on={"clicked(id)": "root.card-clicked(id);",
                      "drag-start(id, x, y)": f"root.drag-id = id; root.drag-title = card.title; root.drag-x = x; root.drag-y = y; root.grab-dx = x - self.absolute-position.x; root.grab-dy = y - self.absolute-position.y;",
                      "drag-move(x, y)": "root.drag-x = x; root.drag-y = y;",
                      "drag-end": "root.card-moved(root.drag-id, root.columns[root.target-col].id, root.target-index); root.drag-id = -1;"}),
                W("Rectangle", height="38px", border_radius="10px", background="transparent")[
                    W("HorizontalLayout", padding_left="10px", spacing="8px")[
                        W("Text", text=q("+  Add a card"), font_size="13px", font_weight="600", color=MUTED,
                          vertical_alignment="center"),
                    ],
                    W("TouchArea", mouse_cursor="pointer", on={"clicked": f"root.add-card({col}.id);"}),
                ],
            ],
        ]

    # Wide: every column, side by side, in one area that scrolls both ways.
    f.add("#", W("ScrollView", "board", header="if !root.compact", content_x="<=> root.scroll-x",
                 content_y="<=> root.scroll-y")[
        W("HorizontalLayout", "cols", spacing=f"{COL_GAP}px", alignment="start")[
            W("VerticalLayout", header="for col[ci] in root.columns", alignment="start")[
                column("ci", "col", f"{COL_W}px", "true"),
            ],
        ],
    ])
    # Where the dragged card will go, and the card under the pointer.
    f.add("#", W("Rectangle", "drop_line", header="if !root.compact && root.drag-id >= 0",
                 x=f"root.scroll-x + root.target-col * {stride}px + {COL_PAD}px",
                 y=f"root.scroll-y + {first}px + root.target-index * {row}px - {CARD_GAP // 2 + 2}px",
                 width=f"{COL_W - 2 * COL_PAD}px", height="4px", border_radius="2px", background=ACCENT))
    f.add("#", W("Rectangle", "ghost", header="if root.drag-id >= 0",
                 x="root.drag-x - root.grab-dx - root.absolute-position.x",
                 y="root.drag-y - root.grab-dy - root.absolute-position.y",
                 width=f"{COL_W - 2 * COL_PAD}px", height=f"{CARD_H}px", border_radius="10px", background="#ffffff",
                 border_width="2px", border_color=ACCENT, drop_shadow_blur="18px", drop_shadow_color="#0f172a33",
                 drop_shadow_offset_y="6px")[
        W("Text", text="root.drag-title", x="12px", y="12px", width="parent.width - 24px", font_size="14px",
          font_weight="600", color=INK, wrap="word-wrap"),
    ])
    # Compact: the columns as chips, one column's cards.
    f.add("#", W("VerticalLayout", "one", header="if root.compact", spacing="10px")[
        W("ScrollView", "chips_scroll", height="40px")[
            W("HorizontalLayout", spacing="8px", padding_top="4px", padding_bottom="4px", alignment="start")[
                W("Chip", header="for col[ci] in root.columns", text='col.name + "  " + col.count',
                  selected="ci == root.current", tint=ACCENT, on={"clicked": "root.current = ci;"}),
            ],
        ],
        W("ScrollView", "one_scroll")[
            W("VerticalLayout", width="one_scroll.visible-width", alignment="start")[
                W("VerticalLayout", header="for col[ci] in root.columns", alignment="start")[
                    W("VerticalLayout", header="if ci == root.current", alignment="start")[
                        column("ci", "col", "one_scroll.visible-width", "false"),
                    ],
                ],
            ],
        ],
    ])
    f.save()

    # BoardTile: a board on the Boards page.
    f = part(ide, p("board_tile"))
    f.struct("BoardItem", [("id", "int"), ("name", "string"), ("color", "color"), ("detail", "string"),
                           ("updated", "string"), ("people", "[string]")])
    f.prop("board", "BoardItem", '{ id: 1, name: "Website relaunch", color: #7c3aed, detail: "14 cards · 4 columns", updated: "Edited 2 h ago" }', "in")
    f.callback("clicked", [("id", "int")])
    f.add("#", W("VerticalLayout", spacing="0px")[
        W("Rectangle", height="8px", background="root.board.color", border_top_left_radius="14px",
          border_top_right_radius="14px"),
        W("VerticalLayout", padding="16px", spacing="6px", alignment="start")[
            W("Text", text="root.board.name", font_size="16px", font_weight="700", color=INK, overflow="elide"),
            W("Text", text="root.board.detail", font_size="12px", color=MUTED),
            W("Rectangle", height="10px"),
            W("HorizontalLayout", spacing="-6px", alignment="start", height="26px")[
                W("Avatar", header="for p in root.board.people", initials="p", tint="root.board.color", size="26px"),
            ],
            W("Text", text="root.board.updated", font_size="11px", color=MUTED),
        ],
    ])
    f.add("#", W("TouchArea", "tile_area", mouse_cursor="pointer", on={"clicked": "root.clicked(root.board.id);"}))
    f.root(width="260px", height="170px", border_radius="14px", background="#ffffff", border_width="1px",
           border_color="tile_area.has-hover ? #c4b5fd : " + LINE, drop_shadow_blur="tile_area.has-hover ? 12px : 0px",
           drop_shadow_color="#0f172a1a")
    f.save()

    # TaskRow: a card in My work.
    f = part(ide, p("task_row"))
    f.struct("Task", [("board", "int"), ("id", "int"), ("title", "string"), ("where", "string"),
                      ("color", "color"), ("due", "string"), ("due_tint", "color"), ("header", "bool")])
    f.prop("task", "Task", '{ id: 1, title: "Write the release notes", where: "Website relaunch · To do", color: #7c3aed, due: "Today", due_tint: #d97706 }', "in")
    f.callback("clicked", [("board", "int"), ("id", "int")])
    f.add("#", W("Text", header="if root.task.header", text="root.task.title", font_size="12px", font_weight="700",
                 color=MUTED, y="parent.height - self.height - 6px", x="4px"))
    f.add("#", W("Rectangle", "trow", header="if !root.task.header", border_radius="10px",
                 background="task_area.has-hover ? #f5f3ff : transparent")[
        W("TouchArea", "task_area", mouse_cursor="pointer",
          on={"clicked": "root.clicked(root.task.board, root.task.id);"}),
        W("HorizontalLayout", padding="10px", spacing="12px")[
            W("Rectangle", width="4px", border_radius="2px", background="root.task.color"),
            W("VerticalLayout", alignment="center", spacing="2px", horizontal_stretch="1")[
                W("Text", text="root.task.title", font_size="14px", font_weight="600", color=INK, overflow="elide"),
                W("Text", text="root.task.where", font_size="12px", color=MUTED, overflow="elide"),
            ],
            W("Rectangle", header='if root.task.due != ""', border_radius="6px", height="22px",
              y="(parent.height - self.height) / 2", background="root.task.due_tint.transparentize(88%)")[
                W("HorizontalLayout", padding_left="8px", padding_right="8px")[
                    W("Text", text="root.task.due", font_size="11px", font_weight="600", color="root.task.due_tint",
                      vertical_alignment="center"),
                ],
            ],
        ],
    ])
    f.root(height="root.task.header ? 34px : 62px")
    f.save()

    # CheckRow: an item of a card's checklist.
    f = part(ide, p("check_row"))
    f.struct("CheckItem", [("id", "int"), ("text", "string"), ("done", "bool")])
    f.prop("item", "CheckItem", '{ id: 1, text: "Sketch the flows", done: true }', "in")
    f.callback("toggled", [("id", "int")])
    f.callback("removed", [("id", "int")])
    f.add("#", W("HorizontalLayout", spacing="10px", padding_top="4px", padding_bottom="4px")[
        W("Rectangle", "box", width="20px", height="20px", border_radius="6px", y="(parent.height - self.height) / 2",
          background=f"root.item.done ? {ACCENT} : #ffffff", border_width="root.item.done ? 0px : 1.5px",
          border_color="#cbd5e1")[
            W("Text", header="if root.item.done", text=q("✓"), color="#ffffff", font_size="13px", font_weight="700",
              x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"),
            W("TouchArea", mouse_cursor="pointer", on={"clicked": "root.toggled(root.item.id);"}),
        ],
        W("Text", text="root.item.text", font_size="13px", color=f"root.item.done ? {MUTED} : {INK}",
          wrap="word-wrap", vertical_alignment="center", horizontal_stretch="1"),
        W("Rectangle", width="24px", height="24px", border_radius="6px", y="(parent.height - self.height) / 2",
          background="rm_area.has-hover ? #fee2e2 : transparent")[
            W("Text", text=q("×"), font_size="16px", color="#dc2626", x="(parent.width - self.width) / 2",
              y="(parent.height - self.height) / 2"),
            W("TouchArea", "rm_area", mouse_cursor="pointer", on={"clicked": "root.removed(root.item.id);"}),
        ],
    ])
    f.save()

    # NameRow: a member or a label, in the board's settings, with a remove button.
    f = part(ide, p("name_row"))
    f.struct("Named", [("id", "int"), ("name", "string"), ("color", "color")])
    f.prop("item", "Named", '{ id: 1, name: "Dana Reyes", color: #0ea5e9 }', "in")
    f.callback("removed", [("id", "int")])
    f.add("#", W("HorizontalLayout", spacing="10px", padding_top="3px", padding_bottom="3px")[
        W("Rectangle", width="14px", height="14px", border_radius="7px", background="root.item.color",
          y="(parent.height - self.height) / 2"),
        W("Text", text="root.item.name", font_size="13px", color=INK, vertical_alignment="center",
          horizontal_stretch="1", overflow="elide"),
        W("Rectangle", width="24px", height="24px", border_radius="6px", y="(parent.height - self.height) / 2",
          background="nm_area.has-hover ? #fee2e2 : transparent")[
            W("Text", text=q("×"), font_size="16px", color="#dc2626", x="(parent.width - self.width) / 2",
              y="(parent.height - self.height) / 2"),
            W("TouchArea", "nm_area", mouse_cursor="pointer", on={"clicked": "root.removed(root.item.id);"}),
        ],
    ])
    f.save()
