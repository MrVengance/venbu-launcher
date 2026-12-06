const assert = require("node:assert/strict");
const {publicInstaller}=require("./site.js");
const release={draft:false,prerelease:false,tag_name:"v2.9.23",assets:[{name:"Venbu-Setup-2.9.23-x64.exe",state:"uploaded",browser_download_url:"https://github.com/MrVengance/venbu-launcher/releases/download/v2.9.23/Venbu-Setup-2.9.23-x64.exe",digest:"sha256:"+"a".repeat(64),size:40000000}]};
assert.equal(publicInstaller(release).version,"2.9.23");
assert.equal(publicInstaller({...release,prerelease:true}),null);
assert.equal(publicInstaller({...release,draft:true}),null);
assert.equal(publicInstaller({...release,assets:[]}),null);
assert.equal(publicInstaller({...release,assets:[...release.assets,...release.assets]}),null);
for(const patch of [{state:"new"},{digest:"bad"},{size:0},{browser_download_url:"https://example.com/installer.exe"}])assert.equal(publicInstaller({...release,assets:[{...release.assets[0],...patch}]}),null);
console.log("Public download validation: PASS");

const checksum={name:release.assets[0].name+".sha256",state:"uploaded",browser_download_url:release.assets[0].browser_download_url+".sha256",size:96};
assert.equal(publicInstaller(release).checksum,null);
assert.equal(publicInstaller({...release,assets:[...release.assets,checksum]}).checksum,checksum.browser_download_url);
for(const bad of [{...checksum,browser_download_url:"https://example.com/checksum"},{...checksum,size:99999},{...checksum,state:"new"}])assert.equal(publicInstaller({...release,assets:[...release.assets,bad]}).checksum,null);
assert.equal(publicInstaller({...release,assets:[...release.assets,checksum,checksum]}).checksum,null);
