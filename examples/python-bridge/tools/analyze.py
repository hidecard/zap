import json,sys
data=json.load(open(sys.argv[1])); json.dump({"count":len(data.get("items",[])),"sum":sum(data.get("items",[]))},open(sys.argv[2],"w"))
