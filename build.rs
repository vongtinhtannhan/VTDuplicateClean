fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/duplicate-finder.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/duplicate-finder.ico")
            .set("ProductName", "VT Duplicate Clean")
            .set("FileDescription", "VT Duplicate Clean")
            .set("CompanyName", "Vong Tinh Tan Nhan - VPP Dang Ngoan")
            .set("LegalCopyright", "Vong Tinh Tan Nhan - http://vppdangngoan.shop")
            .compile()?;
    }
    Ok(())
}
