param(
 [Parameter(Mandatory=$true)][long]$RunId,
 [Parameter(Mandatory=$true)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
 [Parameter(Mandatory=$true)][ValidatePattern('^[a-f0-9]{40}$')][string]$SourceSha,
 [Parameter(Mandatory=$true)][ValidatePattern('^develop/\d+\.\d+(?:\.\d+)?$')][string]$SourceBranch,
 [ValidateRange(1,99)][int]$Candidate=1
)
$ErrorActionPreference='Stop'
$repo='MrVengance/venbu-launcher'
# Draft-only staging. A candidate is never promoted by this script.
$raw=gh run view $RunId --repo $repo --json status,conclusion,headSha,headBranch,workflowName,attempt
if ($LASTEXITCODE -ne 0) {throw 'Cannot read CI run'}
$run=($raw -join "`n") | ConvertFrom-Json
if ($run.status -ne 'completed' -or $run.conclusion -ne 'success' -or $run.workflowName -ne 'Venbu Windows CI' -or $run.headBranch -cne $SourceBranch -or $run.headSha -cne $SourceSha) {throw 'Select the successful exact candidate CI run'}
$tag="v$Version-rc.$Candidate"
gh release view $tag --repo $repo *> $null
if ($LASTEXITCODE -eq 0) {throw 'Existing release; refusing to overwrite'}
gh api "repos/$repo/git/ref/tags/$tag" *> $null
if ($LASTEXITCODE -eq 0) {throw 'Existing tag; refusing to overwrite'}
$stage=Join-Path ([System.IO.Path]::GetTempPath()) ('venbu-release-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $stage | Out-Null
try {
 foreach ($name in @('venbu-windows-installer','venbu-release-ready','venbu-candidate-evidence')) {
  $dir=Join-Path $stage $name
  gh run download $RunId --repo $repo --name $name --dir $dir
  if ($LASTEXITCODE -ne 0) {throw "Cannot retrieve $name"}
 }
 $evidencePath=Join-Path $stage 'venbu-candidate-evidence/release-manifest.json'
 $smokePath=Join-Path $stage 'venbu-candidate-evidence/runtime-smoke.json'
 $evidence=Get-Content $evidencePath -Raw | ConvertFrom-Json
 if ($evidence.git_commit -cne $SourceSha -or [string]$evidence.run_id -cne [string]$RunId -or [string]$evidence.run_attempt -cne [string]$run.attempt -or $evidence.channel -cne 'candidate' -or $evidence.fabric_development_smoke_verified -ne $true) {throw 'Candidate provenance mismatch'}
 $smoke=@(Get-Content $smokePath -Raw | ConvertFrom-Json)
 $expected=@('1.20.6','1.21','1.21.1','1.21.2','1.21.3','1.21.4')
 if ($smoke.Count -ne $expected.Count -or @(Compare-Object @($smoke.mc | Sort-Object) @($expected | Sort-Object)).Count -ne 0) {throw 'Runtime smoke matrix mismatch'}
 foreach($row in $smoke) {
  if ($row.commit -cne $SourceSha -or [string]$row.run_id -cne [string]$RunId -or [string]$row.attempt -cne [string]$run.attempt -or $row.normal -ne $true -or $row.safe -ne $true -or $row.manager -ne $true) {throw 'Invalid runtime smoke evidence'}
 }
 $installer=Join-Path $stage "venbu-windows-installer/Venbu-Setup-$Version-x64.exe"
 $zip=Join-Path $stage 'venbu-release-ready/venbu-windows-x64.zip'
 $files=@($installer,$zip)
 $verified=Join-Path $stage 'verified'
 New-Item -ItemType Directory $verified | Out-Null
 foreach ($file in $files) {
  $record=@($evidence.artifacts | Where-Object {$_.name -ceq [IO.Path]::GetFileName($file)})
  if ($record.Count -ne 1 -or !(Test-Path -LiteralPath $file -PathType Leaf)) {throw "Missing evidence for $file"}
  $actual=(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($actual -cne $record[0].sha256.ToLowerInvariant() -or (Get-Item -LiteralPath $file).Length -ne $record[0].bytes) {throw "Hash/size mismatch: $file"}
  $name=[IO.Path]::GetFileName($file)
  Copy-Item -LiteralPath $file -Destination (Join-Path $verified $name)
  [IO.File]::WriteAllText((Join-Path $verified "$name.sha256"),"$actual  $name`n",[Text.Encoding]::ASCII)
 }
 Copy-Item -LiteralPath $evidencePath -Destination $verified
 Copy-Item -LiteralPath $smokePath -Destination $verified
 $assets=@(Get-ChildItem -LiteralPath $verified -File | ForEach-Object {$_.FullName})
 $notes="Internal RC draft from CI $RunId / $SourceSha. Unsigned candidate. Full Windows gameplay, controlled performance benchmarks, end-to-end account authentication, security review and signing remain separate acceptance gates. Do not publish as stable."
 gh release create $tag --repo $repo --draft --prerelease --latest=false --target $SourceSha --title "Venbu $Version RC $Candidate (draft)" --notes $notes @assets
 if ($LASTEXITCODE -ne 0) {throw 'Draft release creation failed; existing releases are never overwritten'}
 $result=gh release view $tag --repo $repo --json isDraft,isPrerelease,tagName
 if ($LASTEXITCODE -ne 0) {throw 'Cannot verify draft'}
 $release=($result -join "`n") | ConvertFrom-Json
 if (!$release.isDraft -or !$release.isPrerelease -or $release.tagName -cne $tag) {throw 'Draft state mismatch'}
} finally {Remove-Item -LiteralPath $stage -Recurse -Force}
