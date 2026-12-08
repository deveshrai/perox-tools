"""Time & Invoices: the reusable parts (ui/parts/*.slint), made in the designer."""
from builder import W, q, part

INK = "#0f172a"
MUTED = "#64748b"
LINE = "#e6e8f0"
ACCENT = "#4f46e5"
HOVER = "#f6f7fb"


def build_parts(ide, ui_dir):
    p = lambda name: f"{ui_dir}/parts/{name}.slint"

    # Card: a white panel with a title line (and an action link), what's put in it below.
    f = part(ide, p("card"))
    f.prop("title", "string", q(""), "in")
    f.prop("subtitle", "string", q(""), "in")
    f.prop("action", "string", q(""), "in")
    f.prop("pad", "length", "18px", "in")
    f.callback("action-clicked")
    f.root(background="#ffffff", border_radius="14px", border_width="1px", border_color=LINE)
    f.add("#", W("VerticalLayout", "body", padding="root.pad", spacing="12px", alignment="start")[
        W("HorizontalLayout", "head", header='if root.title != ""', spacing="8px")[
            W("VerticalLayout", alignment="center", spacing="2px")[
                W("Text", text="root.title", font_size="15px", font_weight="600", color=INK),
                W("Text", header='if root.subtitle != ""', text="root.subtitle", font_size="12px", color=MUTED),
            ],
            W("Rectangle", horizontal_stretch="1"),
            W("Rectangle", "link", header='if root.action != ""', border_radius="8px",
              background=f"link_area.has-hover ? #eef2ff : transparent")[
                W("HorizontalLayout", padding_left="8px", padding_right="8px")[
                    W("Text", text="root.action", font_size="13px", font_weight="600", color=ACCENT,
                      vertical_alignment="center"),
                ],
                W("TouchArea", "link_area", mouse_cursor="pointer", on={"clicked": "root.action-clicked();"}),
            ],
        ],
        W("@children"),
    ])
    f.save()

    # ActionButton: the app's button: primary (filled), plain, or for deleting.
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
           background=f"!root.enabled ? #f1f5f9 : root.primary ? (btn_area.pressed ? #3730a3 : btn_area.has-hover ? #4338ca : {ACCENT}) : btn_area.pressed ? #e2e8f0 : btn_area.has-hover ? (root.danger ? #fef2f2 : #f1f5f9) : #ffffff",
           border_width="root.primary ? 0px : 1px", border_color='root.danger ? #fecaca : ' + LINE,
           accessible_role="button", accessible_label="root.text")
    f.save()

    # StatTile: a figure with its label, a note and an icon.
    f = part(ide, p("stat_tile"))
    f.prop("label", "string", q("Unbilled"), "in")
    f.prop("value", "string", q("$2,480"), "in")
    f.prop("note", "string", q("18.5 h not invoiced"), "in")
    f.prop("icon", "image", None, "in")
    f.prop("tint", "color", ACCENT, "in")
    f.root(background="#ffffff", border_radius="14px", border_width="1px", border_color=LINE,
           min_height="96px", min_width="150px", preferred_width="200px", horizontal_stretch="1")
    f.add("#", W("HorizontalLayout", padding="16px", spacing="14px")[
        W("Rectangle", "badge", width="42px", height="42px", border_radius="12px",
          background="root.tint.transparentize(88%)", y="(parent.height - self.height) / 2")[
            W("Image", source="root.icon", colorize="root.tint", width="20px", height="20px",
              x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"),
        ],
        W("VerticalLayout", alignment="center", spacing="2px")[
            W("Text", text="root.label", font_size="12px", color=MUTED),
            W("Text", text="root.value", font_size="22px", font_weight="700", color=INK, overflow="elide"),
            W("Text", text="root.note", font_size="11px", color=MUTED, overflow="elide"),
        ],
    ])
    f.save()

    # Pill: a short status in its colour.
    f = part(ide, p("pill"))
    f.prop("text", "string", q("Paid"), "in")
    f.prop("tint", "color", "#059669", "in")
    f.root(background="root.tint.transparentize(88%)", border_radius="10px", height="22px")
    f.add("#", W("HorizontalLayout", padding_left="9px", padding_right="9px")[
        W("Text", text="root.text", font_size="11px", font_weight="600", color="root.tint",
          vertical_alignment="center", horizontal_alignment="center"),
    ])
    f.save()

    # Chip: one choice of a filter.
    f = part(ide, p("chip"))
    f.prop("text", "string", q("All"), "in")
    f.prop("selected", "bool", "false", "in")
    f.callback("clicked")
    f.add("#", W("HorizontalLayout", padding_left="14px", padding_right="14px")[
        W("Text", text="root.text", font_size="13px", font_weight="600",
          color=f"root.selected ? #ffffff : {INK}", vertical_alignment="center"),
    ])
    f.add("#", W("TouchArea", "chip_area", mouse_cursor="pointer", on={"clicked": "root.clicked();"}))
    f.root(height="32px", border_radius="16px",
           background=f"root.selected ? {INK} : chip_area.has-hover ? #e2e8f0 : #ffffff",
           border_width="1px", border_color=f"root.selected ? {INK} : {LINE}")
    f.save()

    # Field: a label over what's put in it (a LineEdit, a ComboBox).
    f = part(ide, p("field"))
    f.prop("label", "string", q("Name"), "in")
    f.add("#", W("VerticalLayout", spacing="6px")[
        W("Text", text="root.label", font_size="12px", font_weight="600", color="#475569"),
        W("@children"),
    ])
    f.save()

    # EntryRow: a time entry, or a day's heading in the list.
    f = part(ide, p("entry_row"))
    f.struct("Entry", [("id", "int"), ("header", "bool"), ("day", "string"), ("total", "string"),
                       ("project", "string"), ("client", "string"), ("color", "color"),
                       ("note", "string"), ("duration", "string"), ("amount", "string"),
                       ("billed", "bool"), ("billable", "bool")])
    f.prop("entry", "Entry", '{ id: 1, project: "Website redesign", client: "Northwind", color: #6366f1, note: "Homepage layout and hero", duration: "2:15", amount: "$270.00", billable: true }', "in")
    f.prop("compact", "bool", "false", "in")
    f.callback("clicked", [("id", "int")])
    f.root(height="root.entry.header ? 34px : 60px")
    f.add("#", W("HorizontalLayout", header="if root.entry.header", padding_top="12px", padding_left="4px",
                 padding_right="4px")[
        W("Text", text="root.entry.day", font_size="12px", font_weight="700", color=MUTED),
        W("Rectangle", horizontal_stretch="1"),
        W("Text", text="root.entry.total", font_size="12px", font_weight="700", color=MUTED),
    ])
    f.add("#", W("Rectangle", "row", header="if !root.entry.header", border_radius="10px",
                 background=f"row_area.has-hover ? {HOVER} : transparent")[
        W("TouchArea", "row_area", mouse_cursor="pointer", on={"clicked": "root.clicked(root.entry.id);"}),
        W("HorizontalLayout", padding="10px", spacing="12px")[
            W("Rectangle", width="10px", height="10px", border_radius="5px", background="root.entry.color",
              y="(parent.height - self.height) / 2"),
            W("VerticalLayout", alignment="center", spacing="2px", horizontal_stretch="1")[
                W("Text", text='root.entry.project + "  ·  " + root.entry.client', font_size="14px",
                  font_weight="600", color=INK, overflow="elide"),
                W("Text", text='root.entry.note == "" ? "No description" : root.entry.note', font_size="12px",
                  color=MUTED, overflow="elide"),
            ],
            W("Text", header="if !root.compact", text="root.entry.billable ? root.entry.amount : \"Not billable\"",
              font_size="13px", color=MUTED, vertical_alignment="center", horizontal_alignment="right",
              min_width="90px"),
            W("VerticalLayout", alignment="center", spacing="3px")[
                W("Text", text="root.entry.duration", font_size="15px", font_weight="700", color=INK,
                  horizontal_alignment="right"),
                W("Text", header="if root.entry.billed", text=q("Invoiced"), font_size="10px",
                  font_weight="600", color="#059669", horizontal_alignment="right"),
            ],
        ],
    ])
    f.save()

    # InvoiceRow: an invoice in the list.
    f = part(ide, p("invoice_row"))
    f.struct("InvoiceItem", [("id", "int"), ("number", "string"), ("client", "string"),
                             ("issued", "string"), ("due", "string"), ("amount", "string"),
                             ("status", "string"), ("tint", "color"), ("selected", "bool")])
    f.prop("item", "InvoiceItem", '{ id: 1, number: "INV-2026-014", client: "Northwind Traders", issued: "Dec 1", due: "Dec 15", amount: "$3,240.00", status: "Sent", tint: #d97706 }', "in")
    f.callback("clicked", [("id", "int")])
    f.root(height="64px", border_radius="10px",
           background=f"root.item.selected ? #eef2ff : inv_area.has-hover ? {HOVER} : transparent")
    f.add("#", W("TouchArea", "inv_area", mouse_cursor="pointer", on={"clicked": "root.clicked(root.item.id);"}))
    f.add("#", W("HorizontalLayout", padding_left="12px", padding_right="12px", spacing="12px")[
        W("VerticalLayout", alignment="center", spacing="3px", horizontal_stretch="1")[
            W("Text", text="root.item.client", font_size="14px", font_weight="600", color=INK, overflow="elide"),
            W("Text", text='root.item.number + "  ·  due " + root.item.due', font_size="12px", color=MUTED,
              overflow="elide"),
        ],
        W("VerticalLayout", alignment="center", spacing="4px")[
            W("Text", text="root.item.amount", font_size="14px", font_weight="700", color=INK,
              horizontal_alignment="right"),
            W("HorizontalLayout", alignment="end")[
                W("Pill", text="root.item.status", tint="root.item.tint"),
            ],
        ],
    ])
    f.save()

    # ClientRow: a client (or a project) in a list, with its initials or colour.
    f = part(ide, p("client_row"))
    f.struct("ClientItem", [("id", "int"), ("name", "string"), ("initials", "string"),
                            ("color", "color"), ("detail", "string"), ("amount", "string"),
                            ("selected", "bool"), ("muted", "bool")])
    f.prop("item", "ClientItem", '{ id: 1, name: "Northwind Traders", initials: "NT", color: #0ea5e9, detail: "2 projects · $95/h", amount: "$1,240 unbilled" }', "in")
    f.callback("clicked", [("id", "int")])
    f.root(height="60px", border_radius="10px",
           background=f"root.item.selected ? #eef2ff : client_area.has-hover ? {HOVER} : transparent")
    f.add("#", W("TouchArea", "client_area", mouse_cursor="pointer",
                 on={"clicked": "root.clicked(root.item.id);"}))
    f.add("#", W("HorizontalLayout", padding_left="10px", padding_right="12px", spacing="12px")[
        W("Rectangle", "avatar", width="36px", height="36px", border_radius="18px",
          background="root.item.color.transparentize(82%)", y="(parent.height - self.height) / 2")[
            W("Text", text="root.item.initials", font_size="13px", font_weight="700", color="root.item.color",
              x="(parent.width - self.width) / 2", y="(parent.height - self.height) / 2"),
        ],
        W("VerticalLayout", alignment="center", spacing="2px", horizontal_stretch="1")[
            W("Text", text="root.item.name", font_size="14px", font_weight="600",
              color=f"root.item.muted ? {MUTED} : {INK}", overflow="elide"),
            W("Text", text="root.item.detail", font_size="12px", color=MUTED, overflow="elide"),
        ],
        W("Text", text="root.item.amount", font_size="12px", font_weight="600", color=MUTED,
          vertical_alignment="center"),
    ])
    f.save()

    # LineRow: a line of an invoice.
    f = part(ide, p("line_row"))
    f.struct("Line", [("id", "int"), ("description", "string"), ("qty", "string"),
                      ("rate", "string"), ("amount", "string")])
    f.prop("line", "Line", '{ id: 1, description: "Website redesign: design and build", qty: "24.5", rate: "$95.00", amount: "$2,327.50" }', "in")
    f.prop("editable", "bool", "false", "in")
    f.prop("compact", "bool", "false", "in")
    f.callback("remove", [("id", "int")])
    f.add("#", W("HorizontalLayout", padding_top="10px", padding_bottom="10px", spacing="12px")[
        W("Text", text="root.line.description", font_size="13px", color=INK, wrap="word-wrap",
          horizontal_stretch="1", vertical_alignment="center"),
        W("Text", header="if !root.compact", text="root.line.qty", font_size="13px", color=MUTED,
          width="56px", horizontal_alignment="right", vertical_alignment="center"),
        W("Text", header="if !root.compact", text="root.line.rate", font_size="13px", color=MUTED,
          width="84px", horizontal_alignment="right", vertical_alignment="center"),
        W("Text", text="root.line.amount", font_size="13px", font_weight="600", color=INK,
          width="96px", horizontal_alignment="right", vertical_alignment="center"),
        W("Rectangle", "remove_btn", header="if root.editable", width="28px", height="28px",
          border_radius="8px", y="(parent.height - self.height) / 2",
          background="remove_area.has-hover ? #fee2e2 : transparent")[
            W("Text", text=q("×"), font_size="18px", color="#dc2626", x="(parent.width - self.width) / 2",
              y="(parent.height - self.height) / 2"),
            W("TouchArea", "remove_area", mouse_cursor="pointer", on={"clicked": "root.remove(root.line.id);"}),
        ],
    ])
    f.add("#", W("Rectangle", height="1px", y="parent.height - 1px", background=LINE))
    f.save()

    # BarChart: earnings by month.
    f = part(ide, p("bar_chart"))
    f.struct("Bar", [("label", "string"), ("value", "float"), ("amount", "string"), ("current", "bool")])
    f.prop("bars", "[Bar]", '[{ label: "Jul", value: 0.45, amount: "$3.1k" }, { label: "Aug", value: 0.7, amount: "$4.8k" }, { label: "Sep", value: 0.55, amount: "$3.8k" }, { label: "Oct", value: 0.9, amount: "$6.2k" }, { label: "Nov", value: 0.62, amount: "$4.3k" }, { label: "Dec", value: 0.3, amount: "$2.1k", current: true }]', "in")
    f.root(min_height="180px")
    f.add("#", W("HorizontalLayout", spacing="10px")[
        W("VerticalLayout", header="for bar in root.bars", spacing="6px")[
            W("Rectangle", "area", vertical_stretch="1")[
                W("Rectangle", "fill", width="parent.width", height="max(4px, (parent.height - 18px) * bar.value)",
                  y="parent.height - self.height", border_radius="6px",
                  background="bar.current ? #4f46e5 : #c7d2fe"),
                W("Text", text="bar.amount", font_size="10px", font_weight="600", color=MUTED,
                  width="parent.width", horizontal_alignment="center", y="fill.y - 16px"),
            ],
            W("Text", text="bar.label", font_size="11px", color=MUTED, horizontal_alignment="center"),
        ],
    ])
    f.save()
