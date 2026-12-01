-- gruvbox-material queda instalado como alternativa manual.
-- El colorscheme activo lo controla aspire-core (lua/aspire/theme.lua),
-- así que NO forzamos `colorscheme = "gruvbox-material"` aquí.
-- Para volver a usarlo puntualmente:  :colorscheme gruvbox-material
return {
  {
    "sainnhe/gruvbox-material",
    lazy = true,
    priority = 1000,
    init = function()
      vim.o.background = "dark"
      vim.g.gruvbox_material_palette = "material"
      vim.g.gruvbox_material_background = "medium"
      vim.g.gruvbox_material_enable_italic = true
      vim.g.gruvbox_material_transparent_background = 0
    end,
  },
}
