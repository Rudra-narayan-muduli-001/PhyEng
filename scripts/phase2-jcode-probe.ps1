param(
    [string]$Prompt = "Reply with exactly: PLE_JCODE_OK"
)

$ErrorActionPreference = "Stop"

$jcode = if ([string]::IsNullOrWhiteSpace($env:JCODE_BIN)) {
    Get-Command jcode -ErrorAction SilentlyContinue
} else {
    Get-Command $env:JCODE_BIN -ErrorAction SilentlyContinue
}
if (-not $jcode) {
    throw "JCode CLI was not found. Set JCODE_BIN or put jcode on PATH, then rerun this probe."
}

$defaultBaseUrl = "https://generativelanguage.googleapis.com/v1beta/openai/"
if ([string]::IsNullOrWhiteSpace($env:OPENAI_BASE_URL)) {
    $env:OPENAI_BASE_URL = $defaultBaseUrl
}

$required = @("OPENAI_API_KEY", "MODEL_NAME")
$missing = @($required | Where-Object { [string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($_)) })
if ($missing.Count -gt 0) {
    throw "Missing required runtime-style variables: $($missing -join ', '). Set them from the PLE proxy; values are never printed."
}

$homePath = Join-Path ([IO.Path]::GetTempPath()) ("ple-jcode-phase2-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $homePath | Out-Null
$previousHome = $env:JCODE_HOME

try {
    $env:JCODE_HOME = $homePath
    $stdout = & $jcode.Source --quiet --no-update --no-selfdev --provider openai --model $env:MODEL_NAME run --json $Prompt 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "JCode exited with code $LASTEXITCODE. Process output was suppressed to avoid exposing runtime credentials."
    }

    $raw = ($stdout -join [Environment]::NewLine)
    try {
        $result = $raw | ConvertFrom-Json -ErrorAction Stop
    } catch {
        throw "JCode did not return the documented JSON result. Output was not echoed to avoid leaking sensitive data."
    }

    if ([string]::IsNullOrWhiteSpace([string]$result.text)) {
        throw "JCode returned JSON without a non-empty final text field."
    }

    [pscustomobject]@{
        status = "ok"
        provider = $result.provider
        model = $result.model
        final_text = $result.text
        isolated_home = $homePath
        home_removed = $true
        run_usage_available = ($null -ne $result.PSObject.Properties["run_usage"])
    } | ConvertTo-Json -Depth 8
} finally {
    if ($null -eq $previousHome) {
        Remove-Item Env:JCODE_HOME -ErrorAction SilentlyContinue
    } else {
        $env:JCODE_HOME = $previousHome
    }
    if (Test-Path -LiteralPath $homePath) {
        Remove-Item -LiteralPath $homePath -Recurse -Force -ErrorAction SilentlyContinue
    }
}
