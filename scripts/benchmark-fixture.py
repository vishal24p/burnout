import json
import sys
from pathlib import Path
root = Path(sys.argv[1]) / "sessions" / "2026" / "12" / "18"
root.mkdir(parents=True, exist_ok=True)
turn = json.dumps({"type":"turn_context", "payload":{"model":"fixture","effort":"medium"}})
filler = json.dumps({"type":"response_item","payload":{"text":"synthetic rollout body " * 13}})
events = "\n".join(turn + "\n" + filler + "\n" + json.dumps({"type":"event_msg","payload":{"type":"token_count", "info":{"total_token_usage":{"total_tokens":i*30}}}}) for i in range(1,151))+"\n"
for i in range(500):
    meta = json.dumps({"type":"session_meta","payload":{"id":str(i),"cwd":"/fixture/Project","timestamp":"2026-12-18T00:00:00Z"}})
    (root / f"rollout-{i}.jsonl").write_text(meta+"\n"+events)
