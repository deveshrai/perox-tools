"""IoT Dashboard: the reusable parts (ui/parts/*.slint), made in the designer."""
from builder import W, q, part

BG = "#f3f5f8"
INK = "#0f172a"
MUTED = "#64748b"
FAINT = "#94a3b8"
LINE = "#e2e8f0"
ACCENT = "#0284c7"


def build_parts(ide, ui_dir):
    p = lambda name: f"{ui_dir}/parts/{name}.slint"

    # ActionButton.
    f = part(ide, p("action_button"))
    f.prop("text", "string", q("Save"), "in")
    f.prop("icon", "image", None, "in")
    f.prop("primary", "bool", "false", "in")
    f.prop("danger", "bool", "false", "in")
    f.prop("enabled", "bool", "true", "in")
    f.callback("clicked")
    tint = f"!root.enabled ? {FAINT} : root.primary ? #ffffff : root.danger ? #dc2626 : {INK}"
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
           background=f"!root.enabled ? #f1f5f9 : root.primary ? (btn_area.pressed ? #075985 : btn_area.has-hover ? #0369a1 : {ACCENT}) : btn_area.pressed ? #e2e8f0 : btn_area.has-hover ? (root.danger ? #fef2f2 : #f8fafc) : #ffffff",
           border_width="root.primary ? 0px : 1px", border_color="root.danger ? #fecaca : " + LINE,
           accessible_role="button", accessible_label="root.text")
    f.save()

    # Chip.
    f = part(ide, p("chip"))
    f.prop("text", "string", q("All"), "in")
    f.prop("selected", "bool", "false", "in")
    f.callback("clicked")
    f.add("#", W("HorizontalLayout", padding_left="12px", padding_right="12px")[
        W("Text", text="root.text", font_size="12px", font_weight="600",
          color=f"root.selected ? #ffffff : {INK}", vertical_alignment="center"),
    ])
    f.add("#", W("TouchArea", "chip_area", mouse_cursor="pointer", on={"clicked": "root.clicked();"}))
    f.root(height="28px", border_radius="14px",
           background=f"root.selected ? {INK} : chip_area.has-hover ? #f1f5f9 : #ffffff",
           border_width="1px", border_color=f"root.selected ? {INK} : {LINE}")
    f.save()

    # Tile: one reading or control on the dashboard. `kind`: 0 a value with its recent
    # history, 1 a gauge, 2 a switch, 3 a slider, 4 text.
    f = part(ide, p("tile"))
    f.struct("TileItem", [("id", "int"), ("kind", "int"), ("title", "string"), ("value", "string"),
                          ("unit", "string"), ("detail", "string"), ("spark", "string"), ("arc", "string"),
                          ("level", "float"), ("on", "bool"), ("color", "color"), ("stale", "bool"),
                          ("alert", "bool"), ("low", "string"), ("high", "string")])
    f.prop("tile", "TileItem", '{ id: 1, kind: 0, title: "Living room", value: "21.4", unit: "°C", detail: "home/living/temperature · 12 s ago", spark: "M 0 20 L 10 18 L 20 19 L 30 14 L 40 15 L 50 10 L 60 12 L 70 8 L 80 9 L 90 6 L 100 4", color: #0284c7, low: "15", high: "30" }', "in")
    f.prop("editing", "bool", "false", "in")
    f.callback("toggled", [("id", "int")])
    f.callback("set", [("id", "int"), ("value", "float")])
    f.callback("edit", [("id", "int")])
    f.prop("dragging", "bool", "false", "out")
    f.prop("drag_level", "float", "0", "out")
    k = "root.tile.kind"
    lvl = "(root.dragging ? root.drag-level : root.tile.level)"
    f.add("#", W("VerticalLayout", padding="16px", spacing="8px")[
        W("HorizontalLayout", spacing="8px")[
            W("Rectangle", width="8px", height="8px", border_radius="4px", y="(parent.height - self.height) / 2",
              background=f"root.tile.alert ? #ef4444 : root.tile.stale ? {FAINT} : #22c55e"),
            W("Text", text="root.tile.title", font_size="13px", font_weight="600", color=MUTED,
              overflow="elide", horizontal_stretch="1", vertical_alignment="center"),
            W("Rectangle", header="if root.editing", width="26px", height="26px", border_radius="6px",
              background="edit_area.has-hover ? #f1f5f9 : transparent")[
                W("Text", text=q("•••"), font_size="11px", color=MUTED, x="(parent.width - self.width) / 2",
                  y="(parent.height - self.height) / 2"),
                W("TouchArea", "edit_area", mouse_cursor="pointer", on={"clicked": "root.edit(root.tile.id);"}),
            ],
        ],
        # A value: big, with its history under it.
        W("VerticalLayout", header=f"if {k} == 0", spacing="6px", vertical_stretch="1", alignment="start")[
            W("HorizontalLayout", spacing="4px", alignment="start", height="42px", vertical_stretch="0")[
                W("Text", text="root.tile.value", font_size="34px", font_weight="700", vertical_alignment="bottom",
                  color="root.tile.alert ? #dc2626 : " + INK),
                W("Text", text="root.tile.unit", font_size="15px", color=MUTED, vertical_alignment="bottom"),
            ],
            # A Path keeps its viewbox's shape: 100 by 25 here, so the line spans the tile.
            W("Path", commands="root.tile.spark", viewbox_width="100", viewbox_height="25",
              height="self.width / 4", stroke="root.tile.color", stroke_width="2px", fill="transparent"),
        ],
        # A gauge: an arc from low to high.
        W("Rectangle", header=f"if {k} == 1", height="118px", vertical_stretch="1")[
            W("Path", commands=q("M 10 50 A 40 40 0 0 1 90 50"), viewbox_width="100", viewbox_height="55",
              width="min(parent.width, 200px)", height="self.width * 0.55", x="(parent.width - self.width) / 2",
              y="0", stroke=LINE, stroke_width="10px", fill="transparent"),
            W("Path", commands="root.tile.arc", viewbox_width="100", viewbox_height="55",
              width="min(parent.width, 200px)", height="self.width * 0.55", x="(parent.width - self.width) / 2",
              y="0", stroke="root.tile.alert ? #ef4444 : root.tile.color", stroke_width="10px", fill="transparent"),
            W("HorizontalLayout", y="parent.height - 50px", height="34px", alignment="center", spacing="3px")[
                W("Text", text="root.tile.value", font_size="24px", font_weight="700", color=INK),
                W("Text", text="root.tile.unit", font_size="13px", color=MUTED, vertical_alignment="bottom"),
            ],
            W("Text", text="root.tile.low", font_size="11px", color=FAINT, x="(parent.width - min(parent.width, 200px)) / 2 + 4px",
              y="parent.height - 16px"),
            W("Text", text="root.tile.high", font_size="11px", color=FAINT,
              x="(parent.width + min(parent.width, 200px)) / 2 - self.width - 4px", y="parent.height - 16px"),
        ],
        # A switch.
        W("HorizontalLayout", header=f"if {k} == 2", spacing="12px", vertical_stretch="1")[
            W("Text", text="root.tile.value", font_size="28px", font_weight="700", color=INK,
              vertical_alignment="center", horizontal_stretch="1"),
            W("Rectangle", "switch_track", width="56px", height="32px", border_radius="16px",
              y="(parent.height - self.height) / 2",
              background="root.tile.on ? root.tile.color : #cbd5e1")[
                W("Rectangle", width="26px", height="26px", border_radius="13px", background="#ffffff", y="3px",
                  x="root.tile.on ? parent.width - self.width - 3px : 3px",
                  drop_shadow_blur="3px", drop_shadow_color="#0000002e"),
                W("TouchArea", mouse_cursor="pointer", on={"clicked": "root.toggled(root.tile.id);"}),
            ],
        ],
        # A slider: drag to set; what it sends goes on release.
        W("VerticalLayout", header=f"if {k} == 3", spacing="10px", vertical_stretch="1", alignment="center")[
            W("HorizontalLayout", spacing="4px", alignment="start")[
                W("Text", text="root.dragging ? round(root.drag-level * 100) + \"%\" : root.tile.value",
                  font_size="28px", font_weight="700", color=INK),
                W("Text", header="if !root.dragging", text="root.tile.unit", font_size="14px",
                  color=MUTED, vertical_alignment="bottom"),
            ],
            W("Rectangle", "slider", height="24px")[
                W("Rectangle", y="(parent.height - self.height) / 2", height="6px", border_radius="3px",
                  background=LINE)[
                    W("Rectangle", x="0", width=f"parent.width * max(0, min(1, {lvl}))", height="parent.height",
                      border_radius="3px", background="root.tile.color"),
                ],
                W("Rectangle", width="20px", height="20px", border_radius="10px", background="#ffffff",
                  border_width="2px", border_color="root.tile.color", y="2px",
                  x=f"parent.width * max(0, min(1, {lvl})) - self.width / 2"),
                W("TouchArea", mouse_cursor="pointer", on={
                    "pointer-event(event)": "if event.kind == PointerEventKind.down { root.dragging = true; root.drag-level = max(0, min(1, self.mouse-x / self.width)); } else if event.kind == PointerEventKind.up && root.dragging { root.dragging = false; root.set(root.tile.id, root.drag-level); }",
                    "moved": "if root.dragging { root.drag-level = max(0, min(1, self.mouse-x / self.width)); }",
                }),
            ],
        ],
        # Text: the last message.
        W("Text", header=f"if {k} == 4", text="root.tile.value", font_size="15px", color=INK, wrap="word-wrap",
          vertical_stretch="1", max_lines="4"),
        W("Text", text="root.tile.detail", font_size="11px", color=FAINT, overflow="elide"),
    ])
    f.root(min_height="170px", background="#ffffff", border_radius="16px", border_width="1px",
           border_color="root.tile.alert ? #fecaca : " + LINE, drop_shadow_blur="10px",
           drop_shadow_color="#0f172a0d", drop_shadow_offset_y="2px")
    f.save()

    # TopicRow: a topic seen on the broker.
    f = part(ide, p("topic_row"))
    f.struct("TopicItem", [("id", "int"), ("topic", "string"), ("payload", "string"), ("meta", "string"),
                           ("selected", "bool"), ("fresh", "bool")])
    f.prop("item", "TopicItem", '{ id: 1, topic: "home/living/temperature", payload: "21.4", meta: "38 messages · 2 s ago", fresh: true }', "in")
    f.callback("clicked", [("id", "int")])
    f.add("#", W("TouchArea", "topic_area", mouse_cursor="pointer", on={"clicked": "root.clicked(root.item.id);"}))
    f.add("#", W("HorizontalLayout", padding="10px", padding_left="12px", spacing="10px")[
        W("Rectangle", width="6px", height="6px", border_radius="3px", y="(parent.height - self.height) / 2",
          background=f"root.item.fresh ? #22c55e : {LINE}"),
        W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
            W("Text", text="root.item.topic", font_size="13px", font_weight="600", color=INK, overflow="elide",
              font_family=q("monospace")),
            W("Text", text="root.item.payload", font_size="12px", color=MUTED, overflow="elide"),
        ],
        W("Text", text="root.item.meta", font_size="11px", color=FAINT, vertical_alignment="center"),
    ])
    f.root(border_radius="8px", background=f"root.item.selected ? #e0f2fe : topic_area.has-hover ? #f8fafc : transparent")
    f.save()

    # AlertRow: a reading that went past a limit.
    f = part(ide, p("alert_row"))
    f.struct("AlertItem", [("text", "string"), ("meta", "string"), ("active", "bool")])
    f.prop("item", "AlertItem", '{ text: "Freezer is 21 °C (above 0)", meta: "Today 14:02 · home/kitchen/freezer", active: true }', "in")
    f.add("#", W("HorizontalLayout", padding="12px", spacing="12px")[
        W("Rectangle", width="10px", height="10px", border_radius="5px", y="(parent.height - self.height) / 2",
          background=f"root.item.active ? #ef4444 : {FAINT}"),
        W("VerticalLayout", spacing="2px", horizontal_stretch="1")[
            W("Text", text="root.item.text", font_size="14px", font_weight="600", color=INK, wrap="word-wrap"),
            W("Text", text="root.item.meta", font_size="12px", color=MUTED),
        ],
    ])
    f.root(border_radius="10px", background="root.item.active ? #fef2f2 : transparent")
    f.save()
