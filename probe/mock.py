# Stands in for the server of Anthropic: has Claude Code run $1 once.
import json,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
class H(BaseHTTPRequestHandler):
    def log_message(self,*a): pass
    def do_GET(self): self.send_response(404); self.end_headers()
    do_HEAD=do_GET
    def do_POST(self):
        r=json.loads(self.rfile.read(int(self.headers['content-length'])))
        if not self.path.startswith('/v1/messages?'): self.send_response(404); self.end_headers(); return
        done='tool_result' in json.dumps(r['messages']); self.send_response(200); self.send_header('content-type','text/event-stream'); self.end_headers()
        def ev(t,**d): self.wfile.write(f'event: {t}\ndata: {json.dumps(dict(d,type=t))}\n\n'.encode())
        ev('message_start',message={'id':'m','type':'message','role':'assistant','model':r['model'],'content':[],'stop_reason':None,'stop_sequence':None,'usage':{'input_tokens':1,'output_tokens':1}})
        if done: ev('content_block_start',index=0,content_block={'type':'text','text':''}); ev('content_block_delta',index=0,delta={'type':'text_delta','text':'fine'})
        else: ev('content_block_start',index=0,content_block={'type':'tool_use','id':'t','name':'Bash','input':{}}); ev('content_block_delta',index=0,delta={'type':'input_json_delta','partial_json':json.dumps({'command':sys.argv[1],'description':'x'})})
        ev('content_block_stop',index=0); ev('message_delta',delta={'stop_reason':'end_turn' if done else 'tool_use','stop_sequence':None},usage={'output_tokens':1}); ev('message_stop')
ThreadingHTTPServer(('127.0.0.1',int(sys.argv[2])),H).serve_forever()
