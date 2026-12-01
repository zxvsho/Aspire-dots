-- El colorscheme lo controla aspire-core (theme-engine), no LazyVim.
-- Ver lua/aspire/theme.lua: lee la paleta del tema activo y la aplica.
return {
  {
    "LazyVim/LazyVim",
    opts = {
      -- LazyVim exige string o función; una función vacía evita que cargue
      -- su colorscheme por defecto y deja mandar a aspire.theme.
      colorscheme = function() end,
    },
  },
  {
    "nvim-lualine/lualine.nvim",
    opts = {
      options = {
        theme = "aspire",
      },
    },
  },
}
