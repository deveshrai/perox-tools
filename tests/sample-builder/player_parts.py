"""Podcast & Music Player: the reusable parts (ui/parts/*.slint), made in the designer."""
from builder import W, q, part

BG = "#0e0f13"
SURFACE = "#171920"
RAISED = "#1f222b"
LINE = "#2a2e39"
INK = "#f4f4f5"
MUTED = "#9ca3af"
FAINT = "#6b7280"
ACCENT = "#f43f5e"


def build_parts(ide, ui_dir):
    p = lambda name: f"{ui_dir}/parts/{name}.slint"

    # ActionButton: the app's button, on a dark ground.
    f = part(ide, p("action_button"))
    f.prop("text", "string", q("Play"), "in")
    f.prop("icon", "image", None, "in")
    f.prop("primary", "bool", "false", "in")
    f.prop("danger", "bool", "false", "in")
    f.prop("enabled", "bool", "true", "in")
    f.callback("clicked")
    tint = f"!root.enabled ? {FAINT} : root.primary ? #ffffff : root.danger ? #fb7185 : {INK}"
    f.add("#", W("HorizontalLayout", padding_left='root.text == "" ? 9px : 14px',
                 padding_right='root.text == "" ? 9px : 16px', spacing="7px", alignment="center")[
        W("Image", header="if root.icon.width > 0", source="root.icon", colorize=tint, width="16px",
          height="16px", y="(parent.height - self.height) / 2"),
        W("Text", header='if root.text != ""', text="root.text", font_size="13px", font_weight="600",
          color=tint, vertical_alignment="center"),
    ])
    f.add("#", W("TouchArea", "btn_area", enabled="root.enabled", mouse_cursor="pointer",
                 on={"clicked": "root.clicked();"}))
    f.root(height="36px", min_width="36px", border_radius="18px",
           background=f"!root.enabled ? {SURFACE} : root.primary ? (btn_area.pressed ? #be123c : btn_area.has-hover ? #e11d48 : {ACCENT}) : btn_area.pressed ? #2f3340 : btn_area.has-hover ? #292c36 : {RAISED}",
           accessible_role="button", accessible_label="root.text")
    f.save()

    # RoundButton: a transport button (play, next, skip): an icon in a circle.
    f = part(ide, p("round_button"))
    f.prop("icon", "image", None, "in")
    f.prop("size", "length", "40px", "in")
    f.prop("filled", "bool", "false", "in")
    f.prop("active", "bool", "false", "in")
    f.prop("label", "string", q(""), "in")
    f.callback("clicked")
    f.add("#", W("Image", source="root.icon", width="root.size * 0.45", height="root.size * 0.45",
                 x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2",
                 colorize=f"root.filled ? {BG} : root.active ? {ACCENT} : {INK}"))
    f.add("#", W("Text", header='if root.label != ""', text="root.label", font_size="9px", font_weight="700",
                 color=f"root.filled ? {BG} : {INK}", x="(parent.width - self.width) / 2",
                 y="(parent.height - self.height) / 2 + 1px"))
    f.add("#", W("TouchArea", "round_area", mouse_cursor="pointer", on={"clicked": "root.clicked();"}))
    f.root(width="root.size", height="root.size", border_radius="root.size / 2",
           background=f"root.filled ? (round_area.pressed ? #d4d4d8 : #ffffff) : round_area.pressed ? #2f3340 : round_area.has-hover ? {RAISED} : transparent",
           accessible_role="button", accessible_label="root.label")
    f.save()

    # Chip: a choice.
    f = part(ide, p("chip"))
    f.prop("text", "string", q("Albums"), "in")
    f.prop("selected", "bool", "false", "in")
    f.callback("clicked")
    f.add("#", W("HorizontalLayout", padding_left="13px", padding_right="13px")[
        W("Text", text="root.text", font_size="12px", font_weight="600",
          color=f"root.selected ? {BG} : {INK}", vertical_alignment="center"),
    ])
    f.add("#", W("TouchArea", "chip_area", mouse_cursor="pointer", on={"clicked": "root.clicked();"}))
    f.root(height="30px", border_radius="15px",
           background=f"root.selected ? #ffffff : chip_area.has-hover ? #2f3340 : {RAISED}")
    f.save()

    # Cover: a cover picture, or a colour with the title's initials when there's none.
    f = part(ide, p("cover"))
    f.prop("image", "image", None, "in")
    f.prop("has_image", "bool", "false", "in")
    f.prop("tint", "color", "#6366f1", "in")
    f.prop("letters", "string", q("AB"), "in")
    f.prop("radius", "length", "10px", "in")
    f.add("#", W("Text", header="if !root.has_image", text="root.letters", color="#ffffffcc",
                 font_size="min(root.width, root.height) * 0.3", font_weight="800",
                 x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"))
    f.add("#", W("Image", header="if root.has_image", source="root.image", width="100%", height="100%",
                 image_fit="cover"))
    f.add("#", W("@children"))
    f.root(border_radius="root.radius", clip="true",
           background="@linear-gradient(135deg, root.tint 0%, root.tint.darker(60%) 100%)")
    f.save()

    # AlbumTile: an album or a podcast in a grid.
    f = part(ide, p("album_tile"))
    f.struct("AlbumItem", [("id", "int"), ("title", "string"), ("artist", "string"), ("detail", "string"),
                           ("cover", "image"), ("has_cover", "bool"), ("tint", "color"), ("letters", "string"),
                           ("badge", "string")])
    f.prop("item", "AlbumItem", '{ id: 1, title: "Night Drive", artist: "Aurora Lane", detail: "2024 · 8 songs", tint: #6366f1, letters: "ND" }', "in")
    f.callback("clicked", [("id", "int")])
    f.add("#", W("VerticalLayout", spacing="4px")[
        W("Cover", "tile_cover", image="root.item.cover", has_image="root.item.has_cover", tint="root.item.tint",
          letters="root.item.letters", height="self.width", radius="12px")[
            W("Rectangle", header='if root.item.badge != ""', x="parent.width - self.width - 8px", y="8px",
              height="22px", width="max(22px, badge_text.preferred-width + 14px)", border_radius="11px",
              background=ACCENT)[
                W("Text", "badge_text", text="root.item.badge", color="#ffffff", font_size="11px", font_weight="700",
                  x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"),
            ],
        ],
        W("Rectangle", height="4px"),
        W("Text", text="root.item.title", font_size="14px", font_weight="600", color=INK, overflow="elide"),
        W("Text", text="root.item.artist", font_size="12px", color=MUTED, overflow="elide"),
    ])
    f.add("#", W("TouchArea", "tile_area", mouse_cursor="pointer", on={"clicked": "root.clicked(root.item.id);"}))
    f.root(opacity="tile_area.pressed ? 0.75 : 1")
    f.save()

    # TrackRow: a song in a list or the queue.
    f = part(ide, p("track_row"))
    f.struct("TrackItem", [("id", "int"), ("title", "string"), ("subtitle", "string"), ("length", "string"),
                           ("number", "string"), ("cover", "image"), ("has_cover", "bool"), ("tint", "color"),
                           ("letters", "string"), ("playing", "bool")])
    f.prop("item", "TrackItem", '{ id: 1, title: "Midnight Signal", subtitle: "Aurora Lane · Night Drive", length: "3:42", number: "1", tint: #6366f1, letters: "ND" }', "in")
    f.prop("show_cover", "bool", "true", "in")
    f.callback("clicked", [("id", "int")])
    f.add("#", W("TouchArea", "track_area", mouse_cursor="pointer", on={"clicked": "root.clicked(root.item.id);"}))
    f.add("#", W("HorizontalLayout", padding_left="10px", padding_right="14px", padding_top="7px",
                 padding_bottom="7px", spacing="12px")[
        W("Cover", header="if root.show_cover", image="root.item.cover", has_image="root.item.has_cover",
          tint="root.item.tint", letters="root.item.letters", width="44px", height="44px", radius="8px"),
        W("Text", header="if !root.show_cover", text='root.item.playing ? "♪" : root.item.number', width="28px",
          font_size="13px", color=f"root.item.playing ? {ACCENT} : {FAINT}", horizontal_alignment="center",
          vertical_alignment="center"),
        W("VerticalLayout", alignment="center", spacing="2px", horizontal_stretch="1")[
            W("Text", text="root.item.title", font_size="14px", font_weight="600",
              color=f"root.item.playing ? {ACCENT} : {INK}", overflow="elide"),
            W("Text", header='if root.item.subtitle != ""', text="root.item.subtitle", font_size="12px",
              color=MUTED, overflow="elide"),
        ],
        W("Text", text="root.item.length", font_size="12px", color=FAINT, vertical_alignment="center"),
    ])
    f.root(border_radius="10px", background=f"track_area.has-hover ? {RAISED} : transparent")
    f.save()

    # EpisodeRow: a podcast episode: its title, date and length, what it's about, how much
    # of it has been heard, and a button to download or play it.
    f = part(ide, p("episode_row"))
    f.struct("EpisodeItem", [("id", "int"), ("title", "string"), ("meta", "string"), ("summary", "string"),
                             ("heard", "float"), ("state", "int"), ("download", "float"), ("played", "bool"),
                             ("playing", "bool")])
    f.prop("item", "EpisodeItem", '{ id: 1, title: "Ep. 42: Shipping small", meta: "Dec 3 · 48 min", summary: "Why the smallest useful release beats the big launch, and how to plan one.", heard: 0.35, state: 2 }', "in")
    f.prop("play_icon", "image", None, "in")
    f.prop("download_icon", "image", None, "in")
    f.callback("clicked", [("id", "int")])
    f.callback("download", [("id", "int")])
    f.callback("mark", [("id", "int")])
    f.add("#", W("TouchArea", "ep_area", mouse_cursor="pointer", on={"clicked": "root.clicked(root.item.id);"}))
    f.add("#", W("HorizontalLayout", padding="12px", padding_left="14px", spacing="14px")[
        W("VerticalLayout", spacing="4px", horizontal_stretch="1", alignment="center")[
            W("Text", text="root.item.meta", font_size="11px", font_weight="600", color=FAINT),
            W("Text", text="root.item.title", font_size="15px", font_weight="600",
              color=f"root.item.playing ? {ACCENT} : root.item.played ? {MUTED} : {INK}", wrap="word-wrap"),
            W("Text", header='if root.item.summary != ""', text="root.item.summary", font_size="12px", color=MUTED,
              wrap="word-wrap", max_lines="2"),
            W("Rectangle", header="if root.item.heard > 0 && !root.item.played", height="3px", border_radius="2px",
              background=LINE)[
                W("Rectangle", x="0", width="parent.width * root.item.heard", height="parent.height",
                  border_radius="2px", background=ACCENT),
            ],
        ],
        W("VerticalLayout", alignment="center", spacing="6px")[
            W("RoundButton", header="if root.item.state == 2", icon="root.play_icon", size="38px", filled="true",
              on={"clicked": "root.clicked(root.item.id);"}),
            W("RoundButton", header="if root.item.state == 0", icon="root.download_icon", size="38px",
              on={"clicked": "root.download(root.item.id);"}),
            W("Rectangle", header="if root.item.state == 1", width="38px", height="38px", border_radius="19px",
              border_width="2px", border_color=LINE)[
                W("Text", text='round(root.item.download * 100) + "%"', font_size="10px", font_weight="700",
                  color=INK, x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"),
            ],
            W("Rectangle", height="18px")[
                W("Text", text='root.item.played ? "Played" : "Mark"', font_size="10px", color=FAINT,
                  x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"),
                W("TouchArea", mouse_cursor="pointer", on={"clicked": "root.mark(root.item.id);"}),
            ],
        ],
    ])
    f.root(border_radius="12px", background=f"ep_area.has-hover ? {RAISED} : transparent")
    f.save()

    # SeekBar: where it is in the track; drag or click to move.
    f = part(ide, p("seek_bar"))
    f.prop("value", "float", "0.3", "in")
    f.prop("dragging", "bool", "false", "out")
    f.prop("drag_value", "float", "0", "out")
    f.callback("seek", [("value", "float")])
    shown = "(root.dragging ? root.drag-value : root.value)"
    f.add("#", W("TouchArea", "seek_area", mouse_cursor="pointer", on={
        "pointer-event(event)": "if event.kind == PointerEventKind.down { root.dragging = true; root.drag-value = max(0, min(1, self.mouse-x / self.width)); } else if event.kind == PointerEventKind.up && root.dragging { root.dragging = false; root.seek(root.drag-value); }",
        "moved": "if root.dragging { root.drag-value = max(0, min(1, self.mouse-x / self.width)); }",
    }))
    f.add("#", W("Rectangle", "rail", y="(parent.height - self.height) / 2", height="4px", border_radius="2px",
                 background=LINE)[
        W("Rectangle", x="0", width=f"parent.width * max(0, min(1, {shown}))", height="parent.height",
          border_radius="2px", background="#ffffff"),
    ])
    f.add("#", W("Rectangle", "knob", width="seek_area.has-hover || root.dragging ? 14px : 0px",
                 height="self.width", border_radius="self.width / 2", background="#ffffff",
                 x=f"parent.width * max(0, min(1, {shown})) - self.width / 2", y="(parent.height - self.height) / 2"))
    f.root(height="20px", min_width="80px")
    f.save()
