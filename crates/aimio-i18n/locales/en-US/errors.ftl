## Provider and configuration errors.

errors-provider-unconfigured = Provider not configured: { $where }, or run with --mock-translator
errors-provider-where-config-file = set provider base_url / model / api_key in { $path }
errors-provider-where-env = set AIMIO_MD_API_KEY / AIMIO_MD_BASE_URL / AIMIO_MD_MODEL
errors-config-dir-unavailable = Config directory unavailable (no APPDATA / HOME), using built-in defaults
errors-config-read-failed = Config read failed (using built-in defaults): { $error }
    The broken file was kept as config.json.bad in the config directory; restore it manually after fixing.
errors-config-write-failed = Config write failed: { $error }
errors-cancelled = Cancelled
errors-load-interrupted = Document loading was interrupted (the background reader exited unexpectedly); please reopen the document.
errors-not-configured = Provider not configured: { $detail }
errors-http = Network error: { $detail }
errors-protocol = Malformed response: { $detail }
errors-unsupported = This service does not support that operation (no /models endpoint)
errors-status-401 = API key is invalid or expired (HTTP { $code })
errors-status-402 = Insufficient account balance (HTTP { $code })
errors-status-403 = No access to this model (HTTP { $code })
errors-status-404 = Endpoint or model not found (HTTP { $code }); check base_url and model
errors-status-429 = Rate limited, retry later (HTTP { $code })
errors-status-5xx = Service temporarily unavailable, retry later (HTTP { $code })
errors-status-other = Request failed (HTTP { $code })
