pub(super) fn allowed(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none_or(|port| port == 443)
        && url.fragment().is_none()
        && matches!(
            url.host_str(),
            Some(
                "api.github.com"
                    | "github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
            )
        )
}

pub(super) fn get(address: &str, limit: usize) -> Result<(u32, Vec<u8>), String> {
    let url = url::Url::parse(address).map_err(|_| "Invalid update URL.")?;
    if !allowed(&url) {
        return Err("Unexpected update origin.".into());
    }
    #[cfg(windows)]
    {
        super::http_windows::get(address, limit)
    }
    #[cfg(not(windows))]
    {
        let _ = limit;
        Err("Self-update HTTPS is supported only on Windows.".into())
    }
}
