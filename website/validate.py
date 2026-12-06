from html.parser import HTMLParser
from pathlib import Path
import json
import xml.etree.ElementTree as ET
root=Path(__file__).parent
base="https://mrvengance.github.io/venbu-launcher/"
class Page(HTMLParser):
    def __init__(self):
        super().__init__(); self.h1=0; self.links=[]; self.ids=set(); self.schema=[]; self.in_schema=False
    def handle_starttag(self,tag,attrs):
        a=dict(attrs)
        if tag=="h1": self.h1+=1
        if "id" in a:
            assert a["id"] not in self.ids
            self.ids.add(a["id"])
        if tag=="link" or tag=="a": self.links.append(a)
        if tag=="script" and a.get("type")=="application/ld+json": self.in_schema=True
    def handle_endtag(self,tag):
        if tag=="script": self.in_schema=False
    def handle_data(self,data):
        if self.in_schema: self.schema.append(json.loads(data))
for filename,suffix in [("index.html",""),("pl.html","pl.html")]:
    p=Page();p.feed((root/filename).read_text(encoding="utf-8"))
    assert p.h1==1 and len(p.schema)==1
    assert any(a.get("rel")=="canonical" and a.get("href")==base+suffix for a in p.links)
    assert {a.get("hreflang") for a in p.links if a.get("rel")=="alternate"}=={"pl","en","x-default"}
    assert {"development","release-label","release-notes","release-checksum","faq","requirements","contact"}.issubset(p.ids)
    for a in p.links:
        href=a.get("href","")
        if href.startswith("#"): assert href[1:] in p.ids
        if href.startswith("./") and href!="./": assert (root/href[2:]).is_file()
    assert any(x.get("@type")=="SoftwareApplication" for x in p.schema[0]["@graph"])
ns={"s":"http://www.sitemaps.org/schemas/sitemap/0.9"}
assert {e.text for e in ET.parse(root/"sitemap.xml").findall("s:url/s:loc",ns)}=={base,base+"pl.html"}
print("Website metadata, sitemap, local links and structured data: PASS")
