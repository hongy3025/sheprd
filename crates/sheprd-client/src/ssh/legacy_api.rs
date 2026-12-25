//! Read-only worktree queries for a Herdr predating the API stdio bridge.
use super::{Bridge, CANDIDATES, Error, api_ready, command, powershell, quote, start_bridge};
use crate::{Result, catalog::validate_target, session_socket, wsl};
use serde_json::Value;
use std::{io, path::Path, process::Command, sync::atomic::AtomicBool};

fn selector(params: &Value) -> Result<(&'static str, &str)> {
    if params
        .get("trust_repository")
        .is_some_and(|value| value.as_bool() != Some(false))
    {
        return Err(
            io::Error::new(io::ErrorKind::InvalidInput, "unsupported worktree trust").into(),
        );
    }
    match (
        params.get("workspace_id").and_then(Value::as_str),
        params.get("cwd").and_then(Value::as_str),
    ) {
        (Some(id), None) => Ok(("--workspace", id)),
        (None, Some(cwd)) => Ok(("--cwd", cwd)),
        _ => Err(io::Error::new(io::ErrorKind::InvalidInput, "invalid worktree target").into()),
    }
}

fn script(session: &str, flag: &str, value: &str) -> String {
    format!(
        r#"{CANDIDATES}
    if [ -n "$path" ] && [ -x "$path" ]; then
        printf '\n%s\n' 'herdr-remote-output-ready:1'
        exec "$path" --session {session} worktree list {flag} {value} --json 2>&1
    fi
done
exit 127"#,
        session = quote(session),
        value = quote(value),
    )
}

fn posix_command(session: &str, flag: &str, value: &str) -> String {
    format!("/bin/sh -c {}", quote(&script(session, flag, value)))
}

fn windows_command(session: &str, flag: &str, value: &str) -> String {
    let ready = String::from_utf8_lossy(super::READY.trim_ascii_end());
    let session = powershell::quote_powershell_arg(session);
    let value = powershell::quote_powershell_arg(value);
    let mut script = String::from(
        "[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false); \
         $OutputEncoding = [Console]::OutputEncoding; ",
    );
    script.push_str(&format!(
        r#"$paths = [System.Collections.Generic.List[string]]::new(); function Add-Path([string]$path) {{ if (-not [string]::IsNullOrWhiteSpace($path) -and (Test-Path -LiteralPath $path -PathType Leaf) -and $paths -notcontains $path) {{ $paths.Add($path) }} }}; $candidate = Get-Command herdr.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1; if ($null -ne $candidate) {{ Add-Path $candidate.Source }}; $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value; Get-CimInstance Win32_Process -Filter "Name = 'herdr.exe' OR Name = 'herdr-dev.exe'" -ErrorAction SilentlyContinue | ForEach-Object {{ $owner = Invoke-CimMethod -InputObject $_ -MethodName GetOwnerSid -ErrorAction SilentlyContinue; if ($owner.ReturnValue -eq 0 -and $owner.Sid -eq $sid) {{ Add-Path $_.ExecutablePath }} }}; $home = if ([string]::IsNullOrWhiteSpace($env:HERDR_HOME)) {{ Join-Path $env:USERPROFILE '.herdr' }} else {{ $env:HERDR_HOME }}; $current = Get-Item -LiteralPath (Join-Path $home 'packages\standalone\current') -Force -ErrorAction SilentlyContinue; if ($null -ne $current -and -not [string]::IsNullOrWhiteSpace([string]$current.Target)) {{ Add-Path (Join-Path ([string]$current.Target) 'herdr.exe') }}; foreach ($path in $paths) {{ [Console]::Out.WriteLine(); [Console]::Out.WriteLine('{ready}'); [Console]::Out.Flush(); & $path --session {session} worktree list {flag} {value} --json 2>&1; exit $LASTEXITCODE }}; exit 127"#
    ));
    powershell::encoded_command(&script)
}

fn start(command: Command, stop: &AtomicBool) -> Result<Bridge> {
    let (stream, child) =
        start_bridge(command, stop, api_ready)?.map_err(|closed| Error::Refused(closed.failure))?;
    Ok(Bridge { stream, child })
}

/// Run the old CLI on the same SSH host and named session as the client.
pub fn ssh_legacy_worktree(
    target: &str,
    session: &str,
    params: &Value,
    stop: &AtomicBool,
) -> Result<Bridge> {
    validate_target(target)?;
    session_socket(Path::new(""), session)?;
    let (flag, value) = selector(params)?;
    let result = start_bridge(
        command(target, &posix_command(session, flag, value)),
        stop,
        api_ready,
    )?;
    let (stream, child) = match result {
        Ok(bridge) => bridge,
        Err(closed) if powershell::rejected_posix(closed.code) => {
            let result = start_bridge(
                command(target, &windows_command(session, flag, value)),
                stop,
                api_ready,
            )?;
            result.map_err(|closed| Error::Refused(closed.failure))?
        }
        Err(closed) => return Err(Error::Refused(closed.failure).into()),
    };
    Ok(Bridge { stream, child })
}

/// Run the old CLI through an application-owned POSIX remote command.
pub fn command_legacy_worktree(
    mut command: Command,
    session: &str,
    params: &Value,
    stop: &AtomicBool,
) -> Result<Bridge> {
    session_socket(Path::new(""), session)?;
    let (flag, value) = selector(params)?;
    command.arg(posix_command(session, flag, value));
    start(command, stop)
}

/// Run the old CLI in the same WSL distribution and named session.
#[cfg(windows)]
pub fn wsl_legacy_worktree(
    distro: &str,
    session: &str,
    params: &Value,
    stop: &AtomicBool,
) -> Result<Bridge> {
    wsl::validate(distro, session)?;
    let (flag, value) = selector(params)?;
    start(wsl::command(distro, &script(session, flag, value)), stop)
}

#[cfg(not(windows))]
pub fn wsl_legacy_worktree(
    distro: &str,
    session: &str,
    _params: &Value,
    _stop: &AtomicBool,
) -> Result<Bridge> {
    wsl::validate(distro, session)?;
    Err(wsl::Error::Unsupported.into())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
