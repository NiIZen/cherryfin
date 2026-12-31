# Serves this folder without caching, takes files by PUT into out/
import http.server,sys,os
os.chdir(os.path.dirname(os.path.abspath(__file__)))
class H(http.server.SimpleHTTPRequestHandler):
    protocol_version='HTTP/1.1'
    def end_headers(s): s.send_header('Cache-Control','no-store'); super().end_headers()
    def translate_path(s,p):
        p=p.split('?')[0]
        if p.startswith('/shots/'): return os.path.join('..',*[x for x in p[7:].split('/') if x not in('','..')])
        return super().translate_path(p)
    def do_PUT(s):
        n=os.path.basename(s.path); os.makedirs('out',exist_ok=True); d=s.rfile.read(int(s.headers['Content-Length'])); open('out/'+n,'ab' if 'append' in s.headers.get('X-Mode','') else 'wb').write(d)
        s.send_response(200); s.send_header('Content-Length','0'); s.end_headers()
    def log_message(s,*a): pass
http.server.ThreadingHTTPServer(('127.0.0.1',8771),H).serve_forever()
