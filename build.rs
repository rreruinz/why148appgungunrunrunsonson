fn main() {
    // Puts assets/icon.ico into the exe (Explorer / taskbar icon).
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.compile().unwrap();
    }
}
