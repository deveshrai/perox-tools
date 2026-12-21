"""Photo Organizer: the reusable parts (ui/parts/*.slint), made in the designer."""
from builder import W, q, part

INK = "#111827"
MUTED = "#6b7280"
LINE = "#e5e7eb"
ACCENT = "#2563eb"


def build_parts(ide, ui_dir):
    p = lambda name: f"{ui_dir}/parts/{name}.slint"

    # ActionButton.
    f = part(ide, p("action_button"))
    f.prop("text", "string", q("Import"), "in")
    f.prop("icon", "image", None, "in")
    f.prop("primary", "bool", "false", "in")
    f.prop("danger", "bool", "false", "in")
    f.prop("dark", "bool", "false", "in")
    f.prop("enabled", "bool", "true", "in")
    f.callback("clicked")
    tint = f"!root.enabled ? #9ca3af : root.primary || root.dark ? #ffffff : root.danger ? #dc2626 : {INK}"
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
           background=f"!root.enabled ? #f3f4f6 : root.primary ? (btn_area.pressed ? #1e40af : btn_area.has-hover ? #1d4ed8 : {ACCENT}) : root.dark ? (btn_area.has-hover ? #ffffff33 : #ffffff1a) : btn_area.pressed ? #e5e7eb : btn_area.has-hover ? (root.danger ? #fef2f2 : #f9fafb) : #ffffff",
           border_width="root.primary || root.dark ? 0px : 1px", border_color="root.danger ? #fecaca : " + LINE,
           accessible_role="button", accessible_label="root.text")
    f.save()

    # Thumb: a photo in the grid, with its favourite mark and, when picking, a check.
    f = part(ide, p("thumb"))
    f.struct("PhotoItem", [("id", "int"), ("image", "image"), ("loaded", "bool"), ("favorite", "bool"),
                           ("picked", "bool"), ("label", "string")])
    f.prop("photo", "PhotoItem", '{ id: 1, favorite: true, label: "IMG_2041" }', "in")
    f.prop("picking", "bool", "false", "in")
    f.callback("clicked", [("id", "int")])
    f.callback("long_pressed", [("id", "int")])
    f.add("#", W("Image", header="if root.photo.loaded", source="root.photo.image", width="100%", height="100%",
                 image_fit="cover"))
    f.add("#", W("Rectangle", header="if root.photo.picked", background="#2563eb33",
                 border_width="3px", border_color=ACCENT))
    f.add("#", W("Rectangle", header="if root.picking", x="parent.width - 28px", y="6px", width="22px",
                 height="22px", border_radius="11px", border_width="2px", border_color="#ffffff",
                 background=f"root.photo.picked ? {ACCENT} : #00000040")[
        W("Text", header="if root.photo.picked", text=q("✓"), color="#ffffff", font_size="12px", font_weight="700",
          x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"),
    ])
    f.add("#", W("Text", header="if root.photo.favorite && !root.picking", text=q("♥"), color="#ffffff",
                 font_size="16px", x="6px", y="parent.height - self.height - 4px"))
    f.add("#", W("TouchArea", "thumb_area", mouse_cursor="pointer", on={"clicked": "root.clicked(root.photo.id);"}))
    f.root(background="thumb_area.has-hover ? #d1d5db : #e5e7eb", clip="true", border_radius="4px")
    f.save()

    # GridRow: a row of the library: a month's heading, or a row of thumbnails.
    f = part(ide, p("grid_row"))
    f.struct("Row", [("header", "bool"), ("title", "string"), ("note", "string"), ("photos", "[PhotoItem]")])
    f.prop("data", "Row", '{ header: true, title: "December 2026", note: "48 photos" }', "in")
    f.prop("size", "length", "160px", "in")
    f.prop("gap", "length", "4px", "in")
    f.prop("picking", "bool", "false", "in")
    f.callback("clicked", [("id", "int")])
    f.add("#", W("HorizontalLayout", header="if root.data.header", padding_top="18px", padding_bottom="8px",
                 spacing="10px")[
        W("Text", text="root.data.title", font_size="17px", font_weight="700", color=INK, vertical_alignment="bottom"),
        W("Text", text="root.data.note", font_size="12px", color=MUTED, vertical_alignment="bottom",
          horizontal_stretch="1"),
    ])
    f.add("#", W("HorizontalLayout", header="if !root.data.header", spacing="root.gap", alignment="start")[
        W("Thumb", header="for ph in root.data.photos", photo="ph", width="root.size", height="root.size",
          picking="root.picking", on={"clicked(id)": "root.clicked(id);"}),
    ])
    f.root(height="root.data.header ? 52px : root.size + root.gap")
    f.save()

    # AlbumTile: an album: its cover, name and count.
    f = part(ide, p("album_tile"))
    f.struct("AlbumItem", [("id", "int"), ("name", "string"), ("count", "string"), ("cover", "image"),
                           ("has_cover", "bool"), ("special", "bool")])
    f.prop("album", "AlbumItem", '{ id: 1, name: "Favourites", count: "24 photos", special: true }', "in")
    f.callback("clicked", [("id", "int")])
    f.add("#", W("VerticalLayout", spacing="6px")[
        W("Rectangle", height="self.width", border_radius="12px", clip="true",
          background="root.album.special ? @linear-gradient(135deg, #fb7185 0%, #f43f5e 100%) : #e5e7eb")[
            W("Image", header="if root.album.has_cover", source="root.album.cover", width="100%", height="100%",
              image_fit="cover"),
            W("Text", header="if !root.album.has_cover", text='root.album.special ? "♥" : "▦"', font_size="40px",
              color="root.album.special ? #ffffff : #9ca3af", x="(parent.width - self.width) / 2",
              y="(parent.height - self.height) / 2"),
        ],
        W("Text", text="root.album.name", font_size="14px", font_weight="600", color=INK, overflow="elide"),
        W("Text", text="root.album.count", font_size="12px", color=MUTED),
    ])
    f.add("#", W("TouchArea", "album_area", mouse_cursor="pointer", on={"clicked": "root.clicked(root.album.id);"}))
    f.root(opacity="album_area.pressed ? 0.8 : 1")
    f.save()

    # InfoRow: a label and its value, in the photo's details.
    f = part(ide, p("info_row"))
    f.struct("Info", [("label", "string"), ("value", "string")])
    f.prop("info", "Info", '{ label: "Camera", value: "Fujifilm X-T5" }', "in")
    f.add("#", W("VerticalLayout", spacing="2px")[
        W("Text", text="root.info.label", font_size="11px", font_weight="600", color="#9ca3af"),
        W("Text", text="root.info.value", font_size="13px", color="#f9fafb", wrap="word-wrap"),
    ])
    f.save()

    # DupRow: one photo of a set of copies: keep it or not.
    f = part(ide, p("dup_row"))
    f.struct("Dup", [("id", "int"), ("image", "image"), ("path", "string"), ("note", "string"), ("keep", "bool"),
                     ("first", "bool")])
    f.prop("dup", "Dup", '{ id: 1, path: "2024/06/IMG_2041.jpg", note: "3.2 MB · Jun 4, 2024", keep: true, first: true }', "in")
    f.callback("toggled", [("id", "int")])
    f.add("#", W("HorizontalLayout", padding="8px", spacing="12px")[
        W("Rectangle", width="56px", height="56px", border_radius="6px", clip="true", background=LINE)[
            W("Image", source="root.dup.image", width="100%", height="100%", image_fit="cover"),
        ],
        W("VerticalLayout", alignment="center", spacing="2px", horizontal_stretch="1")[
            W("Text", text="root.dup.path", font_size="13px", font_weight="600", color=INK, overflow="elide"),
            W("Text", text="root.dup.note", font_size="12px", color=MUTED),
        ],
        W("CheckBox", text='root.dup.keep ? "Keep" : "Delete"', checked="root.dup.keep",
          on={"toggled": "root.toggled(root.dup.id);"}),
    ])
    f.root(background="root.dup.first ? #f9fafb : transparent", border_radius="8px")
    f.save()
