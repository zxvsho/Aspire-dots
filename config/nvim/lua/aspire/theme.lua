-- aspire.theme — colorscheme de Neovim/LazyVim generado por aspire-core.
--
-- Lee la paleta del tema activo desde
--   ~/.config/theme-engine/current/nvim-palette.lua
-- y construye todos los grupos de resaltado (editor, treesitter, LSP y los
-- plugins que usa LazyVim). También vigila theme-engine para reaplicar los
-- colores en caliente cuando cambias de tema con aspire-bg/aspire-themes.

local M = {}

local palette_path = vim.fn.expand("~/.config/theme-engine/current/nvim-palette.lua")
local override_path = vim.fn.expand("~/.config/theme-engine/current/nvim-colorscheme.lua")

local function load_palette()
  local chunk = loadfile(palette_path)
  if not chunk then
    return nil
  end
  local ok, palette = pcall(chunk)
  if not ok or type(palette) ~= "table" then
    return nil
  end
  return palette
end

-- Un tema puede pedir un colorscheme nativo con
-- assets/themes/<id>/include/nvim-colorscheme.lua:
--   return { colorscheme = "dracula" }
-- Si el plugin no está instalado, se ignora y se usa la paleta generada.
local function load_override()
  local chunk = loadfile(override_path)
  if not chunk then
    return nil
  end
  local ok, value = pcall(chunk)
  if not ok or type(value) ~= "table" then
    return nil
  end
  return value
end

local function colors(p)
  local c = {}
  for i = 0, 15 do
    c[i] = p["color" .. i] or p.foreground
  end
  return {
    bg = p.background,
    bg_alt = p.background_alt or p.background,
    fg = p.foreground,
    sel = p.selected or c[4],
    seltext = p.selectedtext or p.background,
    active = p.active or p.selected or c[4],
    urgent = p.urgent or c[1],
    c = c,
  }
end

local function build_groups(p)
  local x = colors(p)
  local bg, bg_alt, fg, sel, seltext, active, urgent = x.bg, x.bg_alt, x.fg, x.sel, x.seltext, x.active, x.urgent
  local c = x.c
  local groups = {}

  local function g(name, spec)
    groups[name] = spec
  end

  local function link(name, target)
    groups[name] = { link = target }
  end

  -- ---------------------------------------------------------------------
  -- Editor
  -- ---------------------------------------------------------------------
  g("Normal", { fg = fg, bg = bg })
  g("NormalNC", { fg = fg, bg = bg })
  g("NormalFloat", { fg = fg, bg = bg_alt })
  g("FloatBorder", { fg = active, bg = bg_alt })
  g("FloatTitle", { fg = seltext, bg = active, bold = true })
  g("FloatFooter", { fg = c[8], bg = bg_alt })
  g("Cursor", { fg = bg, bg = fg })
  g("lCursor", { fg = bg, bg = fg })
  g("CursorIM", { fg = bg, bg = fg })
  g("TermCursor", { fg = bg, bg = fg })
  g("CursorLine", { bg = bg_alt })
  g("CursorColumn", { bg = bg_alt })
  g("ColorColumn", { bg = bg_alt })
  g("LineNr", { fg = c[8] })
  g("LineNrAbove", { fg = c[8] })
  g("LineNrBelow", { fg = c[8] })
  g("CursorLineNr", { fg = active, bold = true })
  g("CursorLineFold", { fg = c[8] })
  g("CursorLineSign", { fg = c[8] })
  g("SignColumn", { bg = bg })
  g("FoldColumn", { fg = c[8], bg = bg })
  g("Folded", { fg = c[8], bg = bg_alt })
  g("VertSplit", { fg = bg_alt, bg = bg })
  g("WinSeparator", { fg = bg_alt, bg = bg })
  g("StatusLine", { fg = fg, bg = bg_alt })
  g("StatusLineNC", { fg = c[8], bg = bg_alt })
  g("StatusLineTerm", { fg = fg, bg = bg_alt })
  g("StatusLineTermNC", { fg = c[8], bg = bg_alt })
  g("TabLine", { fg = c[8], bg = bg_alt })
  g("TabLineFill", { bg = bg_alt })
  g("TabLineSel", { fg = active, bg = bg, bold = true })
  g("WinBar", { fg = fg, bg = bg, bold = true })
  g("WinBarNC", { fg = c[8], bg = bg })
  g("Pmenu", { fg = fg, bg = bg_alt })
  g("PmenuSel", { fg = seltext, bg = sel, bold = true })
  g("PmenuSbar", { bg = bg_alt })
  g("PmenuThumb", { bg = c[8] })
  g("PmenuKind", { fg = c[4], bg = bg_alt })
  g("PmenuKindSel", { fg = seltext, bg = sel })
  g("PmenuExtra", { fg = c[8], bg = bg_alt })
  g("PmenuExtraSel", { fg = seltext, bg = sel })
  g("PmenuMatch", { fg = active, bg = bg_alt, bold = true })
  g("PmenuMatchSel", { fg = seltext, bg = sel, bold = true })
  g("WildMenu", { fg = seltext, bg = sel })
  g("MatchParen", { fg = active, bg = bg_alt, bold = true })
  g("Visual", { fg = seltext, bg = sel })
  g("VisualNOS", { fg = seltext, bg = sel })
  g("Search", { fg = seltext, bg = sel })
  g("IncSearch", { fg = bg, bg = active })
  g("CurSearch", { fg = bg, bg = active })
  g("Substitute", { fg = bg, bg = c[3] })
  g("Directory", { fg = c[4] })
  g("Title", { fg = active, bold = true })
  g("Question", { fg = c[2] })
  g("MoreMsg", { fg = c[4], bold = true })
  g("ModeMsg", { fg = c[4], bold = true })
  g("ErrorMsg", { fg = urgent, bold = true })
  g("WarningMsg", { fg = c[3] })
  g("MsgArea", { fg = fg, bg = bg })
  g("MsgSeparator", { fg = bg_alt, bg = bg })
  g("QuickFixLine", { bg = bg_alt, bold = true })
  g("NonText", { fg = c[8] })
  g("SpecialKey", { fg = c[8] })
  g("Whitespace", { fg = bg_alt })
  g("Conceal", { fg = c[8] })
  g("EndOfBuffer", { fg = bg })
  g("SpellBad", { sp = urgent, undercurl = true })
  g("SpellCap", { sp = c[4], undercurl = true })
  g("SpellLocal", { sp = c[6], undercurl = true })
  g("SpellRare", { sp = c[5], undercurl = true })

  -- ---------------------------------------------------------------------
  -- Sintaxis clásica
  -- ---------------------------------------------------------------------
  g("Comment", { fg = c[8], italic = true })
  g("Constant", { fg = c[3] })
  g("String", { fg = c[2] })
  g("Character", { fg = c[2] })
  g("Number", { fg = c[5] })
  g("Boolean", { fg = c[5] })
  g("Float", { fg = c[5] })
  g("Identifier", { fg = fg })
  g("Function", { fg = c[4] })
  g("Statement", { fg = c[5] })
  g("Conditional", { fg = c[5] })
  g("Repeat", { fg = c[5] })
  g("Label", { fg = c[3] })
  g("Operator", { fg = fg })
  g("Keyword", { fg = c[5] })
  g("Exception", { fg = c[1] })
  g("PreProc", { fg = c[6] })
  g("Include", { fg = c[6] })
  g("Define", { fg = c[6] })
  g("Macro", { fg = c[6] })
  g("PreCondit", { fg = c[6] })
  g("Type", { fg = c[6] })
  g("StorageClass", { fg = c[3] })
  g("Structure", { fg = c[6] })
  g("Typedef", { fg = c[6] })
  g("Special", { fg = c[4] })
  g("SpecialChar", { fg = c[3] })
  g("Tag", { fg = c[1] })
  g("Delimiter", { fg = fg })
  g("SpecialComment", { fg = c[8], italic = true })
  g("Debug", { fg = c[1] })
  g("Underlined", { fg = c[4], underline = true })
  g("Ignore", { fg = c[8] })
  g("Error", { fg = urgent, bold = true })
  g("Todo", { fg = bg, bg = c[3], bold = true })

  -- ---------------------------------------------------------------------
  -- Treesitter
  -- ---------------------------------------------------------------------
  link("@comment", "Comment")
  link("@error", "Error")
  link("@none", "NONE")
  g("@variable", { fg = fg })
  g("@variable.builtin", { fg = c[5], italic = true })
  g("@variable.parameter", { fg = fg })
  g("@variable.member", { fg = c[4] })
  link("@constant", "Constant")
  link("@constant.builtin", "Constant")
  link("@constant.macro", "Constant")
  g("@module", { fg = c[6] })
  g("@label", { fg = c[3] })
  g("@string", { fg = c[2] })
  g("@string.escape", { fg = c[3], bold = true })
  g("@string.special", { fg = c[6] })
  g("@string.special.symbol", { fg = c[4] })
  g("@string.special.url", { fg = c[4], underline = true })
  g("@string.regexp", { fg = c[3] })
  g("@character", { fg = c[2] })
  g("@character.special", { fg = c[3] })
  link("@number", "Number")
  link("@boolean", "Boolean")
  link("@float", "Float")
  g("@function", { fg = c[4] })
  g("@function.builtin", { fg = c[4], italic = true })
  g("@function.call", { fg = c[4] })
  g("@function.macro", { fg = c[6] })
  g("@function.method", { fg = c[4] })
  g("@function.method.call", { fg = c[4] })
  g("@constructor", { fg = c[4] })
  g("@operator", { fg = fg })
  g("@keyword", { fg = c[5] })
  g("@keyword.function", { fg = c[5] })
  g("@keyword.operator", { fg = c[5] })
  g("@keyword.return", { fg = c[5] })
  g("@keyword.import", { fg = c[6] })
  g("@keyword.conditional", { fg = c[5] })
  g("@keyword.repeat", { fg = c[5] })
  g("@keyword.exception", { fg = c[1] })
  g("@type", { fg = c[6] })
  g("@type.builtin", { fg = c[6], italic = true })
  g("@type.definition", { fg = c[6] })
  g("@type.qualifier", { fg = c[3] })
  g("@attribute", { fg = c[3] })
  g("@property", { fg = c[4] })
  g("@namespace", { fg = c[6] })
  g("@module.builtin", { fg = c[6] })
  g("@punctuation.delimiter", { fg = fg })
  g("@punctuation.bracket", { fg = fg })
  g("@punctuation.special", { fg = c[6] })
  g("@comment.error", { fg = bg, bg = urgent, bold = true })
  g("@comment.warning", { fg = bg, bg = c[3], bold = true })
  g("@comment.todo", { fg = bg, bg = c[3], bold = true })
  g("@comment.note", { fg = bg, bg = c[6], bold = true })
  g("@markup.heading", { fg = active, bold = true })
  for i = 1, 6 do
    g("@markup.heading." .. i, { fg = active, bold = true })
  end
  g("@markup.italic", { italic = true })
  g("@markup.bold", { bold = true })
  g("@markup.strikethrough", { strikethrough = true })
  g("@markup.underline", { underline = true })
  g("@markup.quote", { fg = c[8], italic = true })
  g("@markup.link", { fg = c[4], underline = true })
  g("@markup.link.label", { fg = c[6] })
  g("@markup.link.url", { fg = c[4], underline = true })
  g("@markup.raw", { fg = c[2] })
  g("@markup.raw.block", { fg = c[2] })
  g("@markup.list", { fg = c[3] })
  g("@markup.list.checked", { fg = c[2] })
  g("@markup.list.unchecked", { fg = c[8] })
  g("@tag", { fg = c[1] })
  g("@tag.builtin", { fg = c[1] })
  g("@tag.attribute", { fg = c[3] })
  g("@tag.delimiter", { fg = c[8] })
  g("@diff.plus", { fg = c[2] })
  g("@diff.minus", { fg = c[1] })
  g("@diff.delta", { fg = c[3] })
  g("@diff.plus.added", { fg = c[2] })
  g("@diff.minus.deleted", { fg = c[1] })

  -- Tokens semánticos del LSP (caen a treesitter si no se definen).
  g("@lsp.type.class", { link = "@type" })
  g("@lsp.type.struct", { link = "@type" })
  g("@lsp.type.enum", { link = "@type" })
  g("@lsp.type.interface", { link = "@type" })
  g("@lsp.type.enumMember", { link = "@constant" })
  g("@lsp.type.function", { link = "@function" })
  g("@lsp.type.method", { link = "@function.method" })
  g("@lsp.type.variable", { link = "@variable" })
  g("@lsp.type.parameter", { link = "@variable.parameter" })
  g("@lsp.type.property", { link = "@property" })
  g("@lsp.type.keyword", { link = "@keyword" })
  g("@lsp.type.string", { link = "@string" })
  g("@lsp.type.number", { link = "@number" })
  g("@lsp.type.boolean", { link = "@boolean" })
  g("@lsp.type.typeParameter", { link = "@type" })
  g("@lsp.mod.deprecated", { strikethrough = true })
  g("@lsp.typemod.variable.readonly", { fg = c[8] })

  -- ---------------------------------------------------------------------
  -- LSP / diagnósticos
  -- ---------------------------------------------------------------------
  g("DiagnosticError", { fg = urgent })
  g("DiagnosticWarn", { fg = c[3] })
  g("DiagnosticInfo", { fg = c[4] })
  g("DiagnosticHint", { fg = c[6] })
  g("DiagnosticOk", { fg = c[2] })
  g("DiagnosticVirtualTextError", { fg = urgent, bg = bg_alt })
  g("DiagnosticVirtualTextWarn", { fg = c[3], bg = bg_alt })
  g("DiagnosticVirtualTextInfo", { fg = c[4], bg = bg_alt })
  g("DiagnosticVirtualTextHint", { fg = c[6], bg = bg_alt })
  g("DiagnosticVirtualTextOk", { fg = c[2], bg = bg_alt })
  g("DiagnosticUnderlineError", { sp = urgent, undercurl = true })
  g("DiagnosticUnderlineWarn", { sp = c[3], undercurl = true })
  g("DiagnosticUnderlineInfo", { sp = c[4], undercurl = true })
  g("DiagnosticUnderlineHint", { sp = c[6], undercurl = true })
  g("DiagnosticUnderlineOk", { sp = c[2], undercurl = true })
  g("DiagnosticFloatingError", { fg = urgent, bg = bg_alt })
  g("DiagnosticFloatingWarn", { fg = c[3], bg = bg_alt })
  g("DiagnosticFloatingInfo", { fg = c[4], bg = bg_alt })
  g("DiagnosticFloatingHint", { fg = c[6], bg = bg_alt })
  g("DiagnosticFloatingOk", { fg = c[2], bg = bg_alt })
  g("DiagnosticSignError", { fg = urgent })
  g("DiagnosticSignWarn", { fg = c[3] })
  g("DiagnosticSignInfo", { fg = c[4] })
  g("DiagnosticSignHint", { fg = c[6] })
  g("DiagnosticSignOk", { fg = c[2] })
  g("DiagnosticDeprecated", { sp = urgent, strikethrough = true })
  g("DiagnosticUnnecessary", { fg = c[8] })
  g("LspReferenceText", { bg = bg_alt })
  g("LspReferenceRead", { bg = bg_alt })
  g("LspReferenceWrite", { bg = bg_alt, underline = true })
  g("LspInlayHint", { fg = c[8], bg = bg_alt, italic = true })
  g("LspSignatureActiveParameter", { fg = active, bold = true })
  g("LspCodeLens", { fg = c[8], italic = true })
  g("LspCodeLensSeparator", { fg = c[8] })
  g("LspInfoBorder", { link = "FloatBorder" })

  -- ---------------------------------------------------------------------
  -- Plugins de LazyVim
  -- ---------------------------------------------------------------------
  -- Telescope
  link("TelescopeNormal", "NormalFloat")
  link("TelescopeBorder", "FloatBorder")
  link("TelescopeTitle", "FloatTitle")
  g("TelescopeSelection", { fg = active, bg = bg_alt, bold = true })
  g("TelescopeSelectionCaret", { fg = active, bg = bg_alt })
  g("TelescopeMultiSelection", { fg = c[6], bg = bg_alt })
  g("TelescopeMatching", { fg = active, bold = true })
  g("TelescopePromptNormal", { fg = fg, bg = bg_alt })
  g("TelescopePromptBorder", { fg = active, bg = bg_alt })
  g("TelescopePromptTitle", { fg = seltext, bg = active, bold = true })
  g("TelescopeResultsNormal", { fg = fg, bg = bg })
  g("TelescopeResultsBorder", { fg = active, bg = bg })
  g("TelescopeResultsTitle", { fg = seltext, bg = active, bold = true })
  g("TelescopePreviewNormal", { fg = fg, bg = bg })
  g("TelescopePreviewBorder", { fg = active, bg = bg })
  g("TelescopePreviewTitle", { fg = seltext, bg = active, bold = true })

  -- neo-tree
  link("NeoTreeNormal", "Normal")
  link("NeoTreeNormalNC", "NormalNC")
  link("NeoTreeWinSeparator", "WinSeparator")
  g("NeoTreeRootName", { fg = active, bold = true })
  g("NeoTreeDirectoryName", { fg = c[4] })
  g("NeoTreeDirectoryIcon", { fg = c[4] })
  g("NeoTreeFileName", { fg = fg })
  g("NeoTreeFileIcon", { fg = c[8] })
  g("NeoTreeIndentMarker", { fg = c[8] })
  g("NeoTreeExpander", { fg = c[8] })
  g("NeoTreeGitAdded", { fg = c[2] })
  g("NeoTreeGitModified", { fg = c[3] })
  g("NeoTreeGitDeleted", { fg = c[1] })
  g("NeoTreeGitUntracked", { fg = c[6] })
  g("NeoTreeGitConflict", { fg = urgent })
  g("NeoTreeSymbolicLinkTarget", { fg = c[6] })

  -- which-key
  g("WhichKey", { fg = active, bold = true })
  g("WhichKeyGroup", { fg = c[4] })
  g("WhichKeyDesc", { fg = fg })
  g("WhichKeySeparator", { fg = c[8] })
  link("WhichKeyFloat", "NormalFloat")
  link("WhichKeyBorder", "FloatBorder")
  g("WhichKeyValue", { fg = c[8] })

  -- noice
  link("NoiceCmdline", "Normal")
  g("NoiceCmdlineIcon", { fg = active })
  link("NoiceCmdlinePopup", "NormalFloat")
  link("NoiceCmdlinePopupBorder", "FloatBorder")
  link("NoiceConfirm", "NormalFloat")
  link("NoiceConfirmBorder", "FloatBorder")
  link("NoiceCmdlinePopupTitle", "FloatTitle")
  g("NoiceFormatProgressDone", { fg = bg, bg = active })
  g("NoiceFormatProgressTodo", { fg = c[8], bg = bg_alt })

  -- gitsigns
  for _, suffix in ipairs({ "Add", "AddNr", "AddLn" }) do
    g("GitSigns" .. suffix, { fg = c[2] })
  end
  for _, suffix in ipairs({ "Change", "ChangeNr", "ChangeLn" }) do
    g("GitSigns" .. suffix, { fg = c[3] })
  end
  for _, suffix in ipairs({ "Delete", "DeleteNr" }) do
    g("GitSigns" .. suffix, { fg = c[1] })
  end
  g("GitSignsTopdelete", { fg = c[1] })
  g("GitSignsChangedelete", { fg = c[3] })
  g("GitSignsUntracked", { fg = c[6] })

  -- bufferline
  g("BufferLineFill", { bg = bg_alt })
  g("BufferLineBackground", { fg = c[8], bg = bg_alt })
  g("BufferLineBufferSelected", { fg = fg, bg = bg, bold = true })
  g("BufferLineBufferVisible", { fg = c[8], bg = bg_alt })
  g("BufferLineIndicatorSelected", { fg = active, bg = bg })
  g("BufferLineModified", { fg = c[3], bg = bg_alt })
  g("BufferLineModifiedSelected", { fg = c[3], bg = bg })
  g("BufferLineCloseButton", { fg = c[8], bg = bg_alt })
  g("BufferLineCloseButtonSelected", { fg = urgent, bg = bg })
  g("BufferLineSeparator", { fg = bg_alt, bg = bg_alt })
  g("BufferLineSeparatorSelected", { fg = bg_alt, bg = bg })

  -- lazy.nvim
  link("LazyNormal", "NormalFloat")
  g("LazyButton", { fg = fg, bg = bg_alt })
  g("LazyButtonActive", { fg = seltext, bg = active, bold = true })
  g("LazySpecial", { fg = active })
  g("LazyProgressDone", { fg = active, bold = true })
  g("LazyProgressTodo", { fg = c[8] })
  g("LazyCommit", { fg = c[3] })
  g("LazyDimmed", { fg = c[8] })
  g("LazyH1", { fg = seltext, bg = active, bold = true })
  g("LazyH2", { fg = active, bold = true })
  g("LazyReasonPlugin", { fg = c[4] })
  g("LazyReasonStart", { fg = c[4] })
  g("LazyReasonSource", { fg = c[4] })
  g("LazyUrl", { fg = c[6], underline = true })
  g("LazyValue", { fg = c[2] })
  g("LazyNoCond", { fg = c[8] })
  g("LazyBoldText", { fg = fg, bold = true })
  g("LazyItalicText", { fg = fg, italic = true })
  g("LazyLocal", { fg = c[3] })
  g("LazyDir", { fg = c[4] })
  g("LazyError", { fg = urgent })
  g("LazyWarning", { fg = c[3] })
  g("LazyInfo", { fg = c[4] })
  g("LazyHint", { fg = c[6] })
  g("LazyComment", { fg = c[8] })

  -- mason
  link("MasonNormal", "NormalFloat")
  g("MasonHeader", { fg = seltext, bg = active, bold = true })
  g("MasonHeaderSecondary", { fg = seltext, bg = c[4], bold = true })
  g("MasonHighlight", { fg = active })
  g("MasonHighlightBlock", { fg = seltext, bg = active })
  g("MasonHighlightBlockBold", { fg = seltext, bg = active, bold = true })
  g("MasonError", { fg = urgent })
  g("MasonWarning", { fg = c[3] })
  g("MasonMuted", { fg = c[8] })
  g("MasonMutedBlock", { fg = c[8], bg = bg_alt })

  -- nvim-notify
  link("NotifyBackground", "NormalFloat")
  for _, level in ipairs({ "ERROR", "WARN", "INFO", "DEBUG", "TRACE" }) do
    local color = ({ ERROR = urgent, WARN = c[3], INFO = c[4], DEBUG = c[8], TRACE = c[5] })[level]
    g("Notify" .. level .. "Border", { fg = color })
    g("Notify" .. level .. "Icon", { fg = color })
    g("Notify" .. level .. "Title", { fg = color, bold = true })
  end

  -- trouble
  link("TroubleNormal", "Normal")
  g("TroubleText", { fg = fg })
  g("TroubleCount", { fg = c[8] })
  g("TroubleFile", { fg = active })
  g("TroubleSource", { fg = c[8] })
  g("TroubleCode", { fg = c[8] })
  g("TroubleFoldIcon", { fg = c[8] })
  g("TroubleIndent", { fg = c[8] })

  -- nvim-cmp
  g("CmpItemAbbr", { fg = fg })
  g("CmpItemAbbrDeprecated", { fg = c[8], strikethrough = true })
  g("CmpItemAbbrMatch", { fg = active, bold = true })
  g("CmpItemAbbrMatchFuzzy", { fg = active, bold = true })
  g("CmpItemMenu", { fg = c[8] })
  g("CmpGhostText", { fg = c[8], italic = true })
  g("CmpDocumentation", { fg = fg, bg = bg_alt })
  g("CmpDocumentationBorder", { fg = active, bg = bg_alt })
  local cmp_kinds = {
    Text = c[8], Method = c[4], Function = c[4], Constructor = c[4],
    Field = c[4], Variable = fg, Class = c[6], Interface = c[6],
    Module = c[6], Property = c[4], Unit = c[3], Value = c[3],
    Enum = c[6], Keyword = c[5], Snippet = c[3], Color = c[6],
    File = c[4], Reference = c[4], Folder = c[4], EnumMember = c[3],
    Constant = c[3], Struct = c[6], Event = c[3], Operator = fg,
    TypeParameter = c[6],
  }
  for kind, color in pairs(cmp_kinds) do
    g("CmpItemKind" .. kind, { fg = color })
  end

  -- blink.cmp (LazyVim 14)
  g("BlinkCmpMenu", { fg = fg, bg = bg_alt })
  g("BlinkCmpMenuBorder", { fg = active, bg = bg_alt })
  g("BlinkCmpMenuSelection", { fg = seltext, bg = sel, bold = true })
  g("BlinkCmpLabel", { fg = fg })
  g("BlinkCmpLabelMatch", { fg = active, bold = true })
  g("BlinkCmpLabelDeprecated", { fg = c[8], strikethrough = true })
  g("BlinkCmpLabelDetail", { fg = c[8] })
  g("BlinkCmpLabelDescription", { fg = c[8] })
  g("BlinkCmpKind", { fg = c[4] })
  g("BlinkCmpSource", { fg = c[8] })
  g("BlinkCmpGhostText", { fg = c[8], italic = true })
  g("BlinkCmpDoc", { fg = fg, bg = bg_alt })
  g("BlinkCmpDocBorder", { fg = active, bg = bg_alt })
  g("BlinkCmpDocSeparator", { fg = c[8] })
  g("BlinkCmpSignatureHelp", { fg = fg, bg = bg_alt })
  g("BlinkCmpSignatureHelpBorder", { fg = active, bg = bg_alt })

  -- snacks.nvim (picker, dashboard, notifier, explorer)
  g("SnacksPicker", { fg = fg, bg = bg })
  g("SnacksPickerBorder", { fg = active, bg = bg })
  g("SnacksPickerTitle", { fg = seltext, bg = active, bold = true })
  link("SnacksPickerBox", "NormalFloat")
  g("SnacksPickerInput", { fg = fg, bg = bg_alt })
  g("SnacksPickerInputBorder", { fg = active, bg = bg_alt })
  g("SnacksPickerInputTitle", { fg = seltext, bg = active, bold = true })
  g("SnacksPickerList", { fg = fg, bg = bg })
  g("SnacksPickerListBorder", { fg = active, bg = bg })
  g("SnacksPickerListTitle", { fg = seltext, bg = active, bold = true })
  g("SnacksPickerPreview", { fg = fg, bg = bg })
  g("SnacksPickerPreviewBorder", { fg = active, bg = bg })
  g("SnacksPickerPreviewTitle", { fg = seltext, bg = active, bold = true })
  g("SnacksPickerMatch", { fg = active, bold = true })
  g("SnacksPickerDir", { fg = c[8] })
  g("SnacksPickerFile", { fg = fg })
  g("SnacksPickerIcon", { fg = c[4] })
  g("SnacksPickerComment", { fg = c[8] })
  g("SnacksPickerBufNr", { fg = c[8] })
  g("SnacksPickerBufFlags", { fg = c[8] })
  g("SnacksPickerCol", { fg = c[8] })
  g("SnacksPickerRow", { fg = c[8] })
  g("SnacksPickerSearch", { fg = bg, bg = c[3] })
  g("SnacksPickerCursorLine", { bg = bg_alt })
  g("SnacksPickerPathHidden", { fg = c[8] })
  g("SnacksPickerPathIgnored", { fg = c[8] })
  g("SnacksPickerToggle", { fg = c[8] })
  g("SnacksPickerPickWin", { fg = fg, bg = bg_alt })
  g("SnacksPickerPickWinCurrent", { fg = seltext, bg = active, bold = true })
  g("SnacksPickerLabel", { fg = c[4] })
  g("SnacksPickerDesc", { fg = c[8] })
  g("SnacksPickerKeymapLhs", { fg = c[4] })
  g("SnacksPickerKeymapRhs", { fg = c[8] })
  g("SnacksPickerGitStatusAdded", { fg = c[2] })
  g("SnacksPickerGitStatusModified", { fg = c[3] })
  g("SnacksPickerGitStatusDeleted", { fg = c[1] })
  g("SnacksPickerGitStatusRenamed", { fg = c[6] })
  g("SnacksPickerGitStatusUntracked", { fg = c[6] })
  g("SnacksPickerVirtualText", { fg = c[8] })
  g("SnacksPickerNoFile", { fg = c[8] })
  g("SnacksPickerPrompt", { fg = active })
  g("SnacksDashboardHeader", { fg = active, bold = true })
  g("SnacksDashboardIcon", { fg = c[4] })
  g("SnacksDashboardKey", { fg = c[3], bold = true })
  g("SnacksDashboardDesc", { fg = fg })
  g("SnacksDashboardDir", { fg = c[8] })
  g("SnacksDashboardFile", { fg = c[6] })
  g("SnacksDashboardFooter", { fg = c[8], italic = true })
  g("SnacksDashboardSpecial", { fg = c[5] })
  g("SnacksDashboardTitle", { fg = active, bold = true })
  for _, level in ipairs({ "INFO", "WARN", "ERROR", "DEBUG", "TRACE" }) do
    local color = ({ INFO = c[4], WARN = c[3], ERROR = urgent, DEBUG = c[8], TRACE = c[5] })[level]
    g("SnacksNotifier" .. level, { fg = color })
    g("SnacksNotifierBorder" .. level, { fg = color })
    g("SnacksNotifierIcon" .. level, { fg = color })
    g("SnacksNotifierTitle" .. level, { fg = color, bold = true })
  end
  g("SnacksIndent", { fg = bg_alt })
  g("SnacksIndentScope", { fg = c[8] })
  g("SnacksIndentChunk", { fg = c[8] })
  link("SnacksExplorerNormal", "Normal")
  link("SnacksExplorerWinSeparator", "WinSeparator")
  link("SnacksTerminal", "Normal")
  g("SnacksWinBar", { fg = c[8], bg = bg })
  g("SnacksWinBarSel", { fg = fg, bg = bg, bold = true })

  -- indent-blankline / mini.indentscope / illuminate
  g("IblIndent", { fg = bg_alt })
  g("IblScope", { fg = c[8] })
  g("IblWhitespace", { fg = bg_alt })
  g("MiniIndentscopeSymbol", { fg = c[8] })
  g("MiniIndentscopeSymbolOff", { fg = bg_alt })
  g("IlluminateIlluminatedWordText", { bg = bg_alt })
  g("IlluminatedWordText", { bg = bg_alt })
  g("IlluminatedWordRead", { bg = bg_alt })
  g("IlluminatedWordWrite", { bg = bg_alt, underline = true })

  -- rainbow delimiters
  g("RainbowDelimiterRed", { fg = c[1] })
  g("RainbowDelimiterYellow", { fg = c[3] })
  g("RainbowDelimiterBlue", { fg = c[4] })
  g("RainbowDelimiterOrange", { fg = c[9] })
  g("RainbowDelimiterGreen", { fg = c[2] })
  g("RainbowDelimiterViolet", { fg = c[5] })
  g("RainbowDelimiterCyan", { fg = c[6] })

  -- navic (breadcrumbs)
  g("NavicText", { fg = fg })
  g("NavicSeparator", { fg = c[8] })
  local navic = {
    File = c[4], Module = c[6], Namespace = c[6], Package = c[3],
    Class = c[6], Method = c[4], Property = fg, Field = fg,
    Constructor = c[4], Enum = c[6], Interface = c[6], Function = c[4],
    Variable = fg, Constant = c[3], String = c[2], Number = c[5],
    Boolean = c[5], Array = fg, Object = fg, Key = c[1], Null = c[5],
    EnumMember = c[3], Struct = c[6], Event = c[3], Operator = fg,
    TypeParameter = c[6],
  }
  for kind, color in pairs(navic) do
    g("NavicIcons" .. kind, { fg = color })
  end

  -- todo-comments
  g("TodoBgTODO", { fg = bg, bg = c[3], bold = true })
  g("TodoFgTODO", { fg = c[3] })
  g("TodoSignTODO", { fg = c[3] })
  g("TodoBgFIX", { fg = bg, bg = urgent, bold = true })
  g("TodoFgFIX", { fg = urgent })
  g("TodoSignFIX", { fg = urgent })
  g("TodoBgHACK", { fg = bg, bg = c[5], bold = true })
  g("TodoFgHACK", { fg = c[5] })
  g("TodoSignHACK", { fg = c[5] })
  g("TodoBgWARN", { fg = bg, bg = c[3], bold = true })
  g("TodoFgWARN", { fg = c[3] })
  g("TodoSignWARN", { fg = c[3] })
  g("TodoBgPERF", { fg = bg, bg = c[6], bold = true })
  g("TodoFgPERF", { fg = c[6] })
  g("TodoSignPERF", { fg = c[6] })
  g("TodoBgNOTE", { fg = bg, bg = c[4], bold = true })
  g("TodoFgNOTE", { fg = c[4] })
  g("TodoSignNOTE", { fg = c[4] })
  g("TodoBgTEST", { fg = bg, bg = c[2], bold = true })
  g("TodoFgTEST", { fg = c[2] })
  g("TodoSignTEST", { fg = c[2] })

  -- flash
  g("FlashLabel", { fg = seltext, bg = active, bold = true })
  g("FlashMatch", { fg = bg, bg = c[3] })
  g("FlashCurrent", { fg = bg, bg = c[2] })
  g("FlashBackdrop", { fg = c[8] })

  -- fidget
  g("FidgetTitle", { fg = active, bold = true })
  g("FidgetTask", { fg = c[8] })

  -- mini.icons / devicons
  g("MiniIconsAzure", { fg = c[4] })
  g("MiniIconsBlue", { fg = c[4] })
  g("MiniIconsCyan", { fg = c[6] })
  g("MiniIconsGreen", { fg = c[2] })
  g("MiniIconsGrey", { fg = fg })
  g("MiniIconsOrange", { fg = c[3] })
  g("MiniIconsPurple", { fg = c[5] })
  g("MiniIconsRed", { fg = c[1] })
  g("MiniIconsYellow", { fg = c[3] })

  return groups
end

local function apply_lualine(p)
  local ok, theme = pcall(require, "lualine.themes.aspire")
  if not ok or type(theme) ~= "table" then
    return
  end
  local x = colors(p)
  local function sec(fg, bg, gui)
    return { fg = fg, bg = bg, gui = gui }
  end
  local function mode(color)
    return {
      a = sec(x.seltext, color, "bold"),
      b = sec(x.fg, x.bg_alt),
      c = sec(x.c[8], x.bg_alt),
    }
  end
  theme.normal = mode(x.active)
  theme.insert = mode(x.c[2])
  theme.visual = mode(x.c[5])
  theme.replace = mode(x.urgent)
  theme.command = mode(x.c[3])
  theme.terminal = mode(x.c[6])
  theme.inactive = {
    a = sec(x.c[8], x.bg_alt),
    b = sec(x.c[8], x.bg_alt),
    c = sec(x.c[8], x.bg_alt),
  }
end

local applied = false

--- Aplica la paleta del tema activo. Devuelve true si pudo leerla.
function M.apply()
  local p = load_palette()
  if not p then
    vim.notify("aspire-theme: no se pudo leer " .. palette_path, vim.log.levels.WARN)
    return false
  end

  -- El tema puede solicitar un colorscheme nativo (include/). Si existe,
  -- se usa tal cual; si el plugin no está instalado, seguimos con la paleta.
  local override = load_override()
  if override and type(override.colorscheme) == "string" then
    local ok = pcall(vim.cmd.colorscheme, override.colorscheme)
    if ok then
      vim.g.colors_name = override.colorscheme
      apply_lualine(p)
      vim.cmd("redraw!")
      return true
    end
  end

  if not applied then
    -- Limpia una sola vez para partir de un estado conocido.
    vim.cmd("highlight clear")
    if vim.fn.exists("syntax_on") == 1 then
      vim.cmd("syntax reset")
    end
    applied = true
  end

  vim.o.background = "dark"
  for name, spec in pairs(build_groups(p)) do
    vim.api.nvim_set_hl(0, name, spec)
  end
  vim.g.colors_name = "aspire"

  apply_lualine(p)
  vim.cmd("redraw!")
  return true
end

--- Vigila ~/.config/theme-engine para reaplicar al cambiar de tema.
function M.watch()
  local uv = vim.uv or vim.loop
  if not uv or not uv.new_fs_event then
    return
  end
  local dir = vim.fn.expand("~/.config/theme-engine")
  local handle = uv.new_fs_event()
  if not handle then
    return
  end
  local timer = uv.new_timer()
  local function refresh()
    timer:stop()
    timer:start(200, 0, vim.schedule_wrap(function()
      M.apply()
    end))
  end
  local ok = pcall(function()
    handle:start(dir, {}, function(err)
      if err then
        return
      end
      refresh()
    end)
  end)
  if not ok then
    return
  end
  M._handle = handle
  M._timer = timer
end

local started = false

function M.setup()
  if started then
    -- Ya hay watcher; solo reaplica (p. ej. al dispararse VimEnter).
    M.apply()
    return
  end
  started = true
  M.apply()
  M.watch()
  vim.api.nvim_create_autocmd("VimEnter", {
    once = true,
    callback = function()
      vim.schedule(function()
        M.apply()
      end)
    end,
  })
end

return M
