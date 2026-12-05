import json, re, sys, collections
src_files, vi_path, tr_path = sys.argv[1].split(','), sys.argv[2], sys.argv[3]
keys=[]
for f in src_files:
    for k in re.findall(r't!\("((?:[^"\\]|\\.)*)"\)', open(f,encoding='utf-8').read()):
        k=k.encode().decode('unicode_escape').encode('latin-1').decode('utf-8') if '\\' in k else k
        if k not in keys: keys.append(k)
tr=json.load(open(tr_path,encoding='utf-8'))
def fnv(s):
    h=0x811C9DC5
    for b in s.encode('utf-8'): h=((h^b)*0x01000193)&0xFFFFFFFF
    return f"{h:08x}"
vi=json.load(open(vi_path,encoding='utf-8'),object_pairs_hook=collections.OrderedDict)
missing=[]
for k in keys:
    if k in tr: vi[fnv(k)]=tr[k]
    elif fnv(k) not in vi: missing.append(k)
json.dump(vi,open(vi_path,'w',encoding='utf-8'),ensure_ascii=False,indent=1)
print("missing:",missing)
