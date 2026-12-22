# wallpaper-rs
This is a simple image manager I wrote in C++ first then to learn a bit of rust I worte it in rust

# Supported OS
It definetly works in linx and mac, should work on windows but I will not be making any promises to support Windows due to mostly I don't care to

# Editor support
## Neovim 
this will auto run the wallpaper-rs binary every time you close the configuration file
```lua
-- wallpaper manager autocommand
vim.api.nvim_create_autocmd({ "BufWinLeave" }, {
    pattern = "wallpaper.conf",
    callback = function()
        vim.system({ vim.fn.expand("path/to/the/wallpaper-rs") }):wait()
    end,
})
```
## Others
_IDK_ and am not currently willing to figure it out atm but I am sure there is a way to figure it out

### Note from me
I am here for free mostly because it feels weird to get paid to do the thing I very much enjoy doing, and I already think I get paid too much to do it for a company so please enjoy =]
