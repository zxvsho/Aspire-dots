-- Tema de lualine generado a partir de la paleta de aspire-core.
-- Se resuelve con `theme = "aspire"` (ver lua/plugins/theme.lua).
local ok, p = pcall(dofile, vim.fn.expand("~/.config/theme-engine/current/nvim-palette.lua"))
if not ok or type(p) ~= "table" then
  p = {}
end

local bg = p.background or "#1e1e1e"
local bg_alt = p.background_alt or bg
local fg = p.foreground or "#d4d4d4"
local sel = p.selected or "#569cd6"
local seltext = p.selectedtext or bg
local active = p.active or sel
local urgent = p.urgent or "#f48771"
local c = {}
for i = 0, 15 do
  c[i] = p["color" .. i] or fg
end

local function sec(f, b, gui)
  return { fg = f, bg = b, gui = gui }
end

local function mode(color)
  return {
    a = sec(seltext, color, "bold"),
    b = sec(fg, bg_alt),
    c = sec(c[8], bg_alt),
  }
end

return {
  normal = mode(active),
  insert = mode(c[2]),
  visual = mode(c[5]),
  replace = mode(urgent),
  command = mode(c[3]),
  terminal = mode(c[6]),
  inactive = {
    a = sec(c[8], bg_alt),
    b = sec(c[8], bg_alt),
    c = sec(c[8], bg_alt),
  },
}
