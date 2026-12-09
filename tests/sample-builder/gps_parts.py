"""GPS Track Explorer: the reusable parts (ui/parts/*.slint), made in the designer."""
from builder import W, q, part

INK = "#111827"
MUTED = "#6b7280"
LINE = "#e5e7eb"
ACCENT = "#0d9488"


def build_parts(ide, ui_dir):
    p = lambda name: f"{ui_dir}/parts/{name}.slint"

    # ActionButton.
    f = part(ide, p("action_button"))
    f.prop("text", "string", q("Import"), "in")
    f.prop("icon", "image", None, "in")
    f.prop("primary", "bool", "false", "in")
    f.prop("danger", "bool", "false", "in")
    f.prop("enabled", "bool", "true", "in")
    f.callback("clicked")
    tint = f"!root.enabled ? #9ca3af : root.primary ? #ffffff : root.danger ? #dc2626 : {INK}"
    f.add("#", W("TouchArea", "btn_area", enabled="root.enabled", mouse_cursor="pointer",
                 on={"clicked": "root.clicked();"}))
    f.add("#", W("HorizontalLayout", padding_left='root.text == "" ? 9px : 13px',
                 padding_right='root.text == "" ? 9px : 15px', spacing="7px", alignment="center")[
        W("Image", header="if root.icon.width > 0", source="root.icon", colorize=tint, width="17px",
          height="17px", y="(parent.height - self.height) / 2"),
        W("Text", header='if root.text != ""', text="root.text", font_size="13px", font_weight="600",
          color=tint, vertical_alignment="center"),
    ])
    f.root(height="34px", min_width="34px", border_radius="8px",
           background=f"!root.enabled ? #f3f4f6 : root.primary ? (btn_area.pressed ? #115e59 : btn_area.has-hover ? #0f766e : {ACCENT}) : btn_area.pressed ? #e5e7eb : btn_area.has-hover ? (root.danger ? #fef2f2 : #f9fafb) : #ffffff",
           border_width="root.primary ? 0px : 1px", border_color="root.danger ? #fecaca : " + LINE,
           drop_shadow_blur="root.primary ? 0px : 2px", drop_shadow_color="#0000000d",
           accessible_role="button", accessible_label="root.text")
    f.save()

    # ActivityRow: one activity in the list.
    f = part(ide, p("activity_row"))
    f.struct("ActivityItem", [("id", "int"), ("name", "string"), ("sport", "string"), ("kind", "int"),
                              ("color", "color"), ("when", "string"), ("distance", "string"), ("time", "string"),
                              ("climb", "string"), ("selected", "bool")])
    f.prop("item", "ActivityItem",
           '{ id: 1, name: "Lauterbrunnen ridge", sport: "Hike", color: #0d9488, when: "Sunday, December 6 · 08:00", distance: "12.4 km", time: "4:12:30", climb: "↑ 964 m" }', "in")
    f.prop("compact", "bool", "false", "in")
    # The sport's icon: the window has them (ui/images), and picks by item.kind.
    f.prop("icon", "image", None, "in")
    f.callback("clicked", [("id", "int")])
    f.add("#", W("TouchArea", "row_area", mouse_cursor="pointer", on={"clicked": "root.clicked(root.item.id);"}))
    f.add("#", W("HorizontalLayout", padding="12px", spacing="14px")[
        W("Rectangle", width="40px", height="40px", border_radius="20px", background="root.item.color.with-alpha(0.14)",
          y="(parent.height - self.height) / 2")[
            W("Image", source="root.icon", colorize="root.item.color", width="20px", height="20px",
              x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"),
        ],
        W("VerticalLayout", alignment="center", spacing="3px", horizontal_stretch="1")[
            W("Text", text="root.item.name", font_size="14px", font_weight="600", color=INK, overflow="elide"),
            W("Text", text='root.compact ? root.item.distance + " · " + root.item.time : root.item.sport + " · " + root.item.when',
              font_size="12px", color=MUTED, overflow="elide"),
        ],
        W("VerticalLayout", header="if !root.compact", alignment="center", spacing="3px", width="110px")[
            W("Text", text="root.item.distance", font_size="14px", font_weight="700", color=INK, horizontal_alignment="right"),
            W("Text", text="root.item.time", font_size="12px", color=MUTED, horizontal_alignment="right"),
        ],
        W("VerticalLayout", alignment="center", width="80px")[
            W("Text", text="root.item.climb", font_size="12px", color=MUTED, horizontal_alignment="right"),
        ],
    ])
    f.root(height="64px", border_radius="10px",
           background=f"root.item.selected ? #ccfbf1 : row_area.has-hover ? #f9fafb : transparent")
    f.save()

    # StatTile: a number with its label.
    f = part(ide, p("stat_tile"))
    f.struct("Stat", [("label", "string"), ("value", "string"), ("unit", "string")])
    f.prop("stat", "Stat", '{ label: "Distance", value: "12.4", unit: "km" }', "in")
    f.add("#", W("VerticalLayout", padding="12px", spacing="4px")[
        W("Text", text="root.stat.label", font_size="11px", font_weight="600", color=MUTED, overflow="elide"),
        W("HorizontalLayout", spacing="4px", alignment="start")[
            W("Text", text="root.stat.value", font_size="20px", font_weight="700", color=INK, vertical_alignment="bottom"),
            W("Text", text="root.stat.unit", font_size="12px", color=MUTED, vertical_alignment="bottom"),
        ],
    ])
    f.root(background="#ffffff", border_radius="10px", border_width="1px", border_color=LINE)
    f.save()

    # ZoneBar: time in one heart-rate zone.
    f = part(ide, p("zone_bar"))
    f.struct("Zone", [("name", "string"), ("range", "string"), ("time", "string"), ("share", "float"),
                      ("color", "color")])
    f.prop("zone", "Zone", '{ name: "Z3 Tempo", range: "142–160", time: "38:12", share: 0.42, color: #eab308 }', "in")
    f.add("#", W("VerticalLayout", spacing="4px")[
        W("HorizontalLayout", spacing="6px")[
            W("Text", text="root.zone.name", font_size="12px", font_weight="600", color=INK),
            W("Text", text="root.zone.range", font_size="11px", color=MUTED, horizontal_stretch="1"),
            W("Text", text="root.zone.time", font_size="12px", color=INK),
        ],
        W("Rectangle", height="8px", border_radius="4px", background="#f3f4f6")[
            W("Rectangle", x="0", width="max(4px, parent.width * root.zone.share)", height="parent.height",
              border_radius="4px", background="root.zone.color"),
        ],
    ])
    f.save()

    # SplitRow: one kilometre (or mile).
    f = part(ide, p("split_row"))
    f.struct("SplitItem", [("n", "string"), ("pace", "string"), ("climb", "string"), ("hr", "string"),
                           ("share", "float")])
    f.prop("split", "SplitItem", '{ n: "1", pace: "5:12 /km", climb: "+18 m", hr: "142", share: 0.7 }', "in")
    f.add("#", W("HorizontalLayout", spacing="8px", padding_top="3px", padding_bottom="3px")[
        W("Text", text="root.split.n", font_size="12px", color=MUTED, width="26px", vertical_alignment="center"),
        W("Rectangle", horizontal_stretch="1", height="18px")[
            W("Rectangle", x="0", width="max(4px, parent.width * root.split.share)", height="parent.height",
              border_radius="4px", background="#99f6e4"),
            W("Text", text="root.split.pace", font_size="12px", font_weight="600", color="#134e4a", x="6px",
              y="(parent.height - self.height) / 2"),
        ],
        W("Text", text="root.split.climb", font_size="12px", color=MUTED, width="54px", horizontal_alignment="right",
          vertical_alignment="center"),
        W("Text", text="root.split.hr", font_size="12px", color="#dc2626", width="34px", horizontal_alignment="right",
          vertical_alignment="center"),
    ])
    f.save()

    # TrackDetails: the numbers beside (or under) the map: stats, zones, splits.
    f = part(ide, p("track_details"))
    f.prop("stats", "[Stat]", '[{ label: "Distance", value: "12.4", unit: "km" }, { label: "Moving time", value: "4:12:30" }, { label: "Climb", value: "964", unit: "m" }, { label: "Avg heart rate", value: "141", unit: "bpm" }]', "in")
    f.prop("zones", "[Zone]", '[{ name: "Z1 Easy", range: "below 123", time: "1:02:10", share: 0.25, color: #60a5fa }, { name: "Z2 Steady", range: "123–141", time: "1:44:02", share: 0.41, color: #34d399 }]', "in")
    f.prop("splits", "[SplitItem]", '[{ n: "1", pace: "11:02 /km", climb: "+96 m", hr: "138", share: 0.6 }, { n: "2", pace: "14:40 /km", climb: "+142 m", hr: "151", share: 0.8 }]', "in")
    f.prop("split_title", "string", q("Splits per kilometre"), "in")
    f.add("#", W("VerticalLayout", spacing="16px", alignment="start")[
        W("FlexboxLayout", "tiles", spacing="10px")[
            W("StatTile", header="for s in root.stats", stat="s", width="(tiles.width - 10px) / 2"),
        ],
        W("VerticalLayout", header="if root.zones.length > 0", spacing="10px")[
            W("Text", text=q("Heart-rate zones"), font_size="14px", font_weight="700", color=INK),
            W("ZoneBar", header="for z in root.zones", zone="z"),
        ],
        W("VerticalLayout", header="if root.splits.length > 0", spacing="4px")[
            W("Text", text="root.split_title", font_size="14px", font_weight="700", color=INK),
            W("SplitRow", header="for s in root.splits", split="s"),
        ],
    ])
    f.save()
