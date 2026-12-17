"""Headed stock Edge -> Windows GSMTC -> exact packaged CLI. Python 3.11+ stdlib only."""
import argparse, ctypes, hashlib, http.server, json, os, re, socket, sqlite3
import subprocess, sys, threading, time, urllib.error, urllib.request
from contextlib import suppress
from pathlib import Path

FIXTURE = "1d08b3e034b4a35bc402e754dd2c8f196f6c840888e850717cb49508efd27a45"
TITLE = "MiruOfflineAcceptance"
SOURCE = "1fdb0000b97a87b8b14f302806f6ae55032ea854"
HTML = b"""<!doctype html><meta charset=utf-8><title>MiruOfflineAcceptance S01E01</title>
<video id=v src=/fixture.mp4 playsinline preload=auto></video>
<button id=play>Play local fixture</button>
<script>
const v = document.getElementById('v'), ms = navigator.mediaSession;
window.choose = n => {
  v.pause(); v.currentTime=0;
  document.title = 'MiruOfflineAcceptance S01E0'+n;
  ms.metadata = new MediaMetadata({title:document.title});
};
function timeline() {
  if (Number.isFinite(v.duration) && v.duration > 0)
    ms.setPositionState({duration:v.duration,playbackRate:1,position:Math.min(v.duration,v.currentTime)});
}
for (const event of ['playing','pause','timeupdate','seeked','ended'])
  v.addEventListener(event, () => {
    ms.playbackState=v.paused ? 'paused' : 'playing';
    timeline();
  });
for (const action of ['play','pause','seekto']) {
  ms.setActionHandler(action, detail => {
    if (action==='play') void v.play();
    if (action==='pause') v.pause();
    if (action==='seekto') v.currentTime=detail.seekTime;
  });
}
document.getElementById('play').addEventListener('click', () => {
  void v.play();
  // This pinned visual fixture has no audio. A low-gain local oscillator
  // makes the headed page eligible for browser media controls; no stream.
  if (!window.audio) {
    const audio = new AudioContext(), o=audio.createOscillator(), g=audio.createGain();
    g.gain.value=0.0001; o.connect(g); g.connect(audio.destination); o.start();
    window.audio=audio; window.toner=o;
  }
  void window.audio.resume();
});
window.choose(1);
</script>"""
FLAGS = ["--disable-background-networking","--disable-sync","--no-first-run","--no-default-browser-check",
         "--disable-component-update","--metrics-recording-only","--no-proxy-server",
         "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost"]
def need(ok, why):
    if not ok:
        raise RuntimeError(why)
def eventually(fn, why, seconds=20):
    end = time.monotonic()+seconds
    while time.monotonic()<end:
        if (v:=fn()):
            return v
        time.sleep(.2)
    raise RuntimeError(why)
def ctrl_c_only_own_console(pid):
    k=ctypes.windll.kernel32
    k.FreeConsole()
    need(k.AttachConsole(pid),"could not attach isolated watch console")
    try:
        pids=(ctypes.c_ulong*16)()
        count=k.GetConsoleProcessList(pids,len(pids))
        need(count==2 and set(pids[:count])=={os.getpid(),pid},"stop console contains unrelated processes")
        need(k.SetConsoleCtrlHandler(None, True),"could not protect stop helper")
        need(k.GenerateConsoleCtrlEvent(0, 0),"could not generate Ctrl+C")
        time.sleep(.5)
    finally:
        k.FreeConsole()
def verify_db(db):
    if not db.is_file():
        return [],[],[]
    with sqlite3.connect(db.as_uri()+"?mode=ro",uri=True,timeout=5) as c:
        c.row_factory=sqlite3.Row
        need(c.execute("pragma quick_check").fetchone()[0]=="ok","database integrity")
        return tuple([dict(i) for i in c.execute(q)] for q in [
            "select * from media order by id","select * from journal order by id","select * from sessions"])
def test(tool, fixture, edge, edgedriver, case, label):
    need(label in {"setup","portable"},"invalid case")
    need(tool.name.lower()=="miru-tool.exe","expected packaged miru-tool.exe")
    need((tool.parent/"BUILD.md").read_text(encoding="utf-8-sig").splitlines().count("Source commit: "+SOURCE)==1,
         "unexpected package provenance")
    clip=fixture.read_bytes()
    need(hashlib.sha256(clip).hexdigest()==FIXTURE,"unexpected synthetic fixture content")
    work=case/label
    work.mkdir(exist_ok=False)
    db=work/"library.sqlite"
    def cli(*args):
        return subprocess.run([str(tool),*map(str,args)],check=True,capture_output=True,
                              text=True,encoding="utf-8",timeout=25).stdout.strip()
    def players():
        return set(cli("players").splitlines())-{""}
    need(not players(),"not a disposable/clean GSMTC session")
    for i in (1,2):
        cli("add",db,f"{TITLE} S01E0{i}")
    cli("threshold",db,50)
    class Handler(http.server.BaseHTTPRequestHandler):
        def log_message(self,*args):
            pass
        def do_GET(self):
            if self.path=="/":
                body,mime=HTML,"text/html; charset=utf-8"
            elif self.path=="/fixture.mp4":
                body,mime=clip,"video/mp4"
            else:
                self.send_error(404)
                return
            chunk=self.headers.get("Range")
            span=re.fullmatch(r"bytes=(\d+)-(\d*)",chunk or "")
            if chunk and (not span or int(span[1])>=len(body)):
                self.send_response(416)
                self.send_header("Content-Range",f"bytes */{len(body)}")
                self.end_headers()
                return
            a,b=(int(span[1]),min(int(span[2]) if span[2] else len(body)-1,len(body)-1)) if span else (0,len(body)-1)
            if a>b:
                self.send_error(416)
                return
            self.send_response(206 if span else 200)
            if span:
                self.send_header("Content-Range",f"bytes {a}-{b}/{len(body)}")
            self.send_header("Accept-Ranges","bytes")
            self.send_header("Content-Type",mime)
            self.send_header("Content-Length",str(b-a+1))
            self.end_headers()
            self.wfile.write(body[a:b+1])
    server=http.server.ThreadingHTTPServer(("127.0.0.1",0),Handler)
    threading.Thread(target=server.serve_forever,daemon=True).start()
    with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(f'http://127.0.0.1:{server.server_port}/',timeout=5) as sanity:
        need(sanity.read() == HTML, 'loopback fixture did not respond exactly')
    with socket.socket() as s:
        s.bind(("127.0.0.1",0))
        driver_port=s.getsockname()[1]
    origin=f"http://127.0.0.1:{driver_port}"
    opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
    driver=watch=None
    sid=""
    def wd(method,path,data=None):
        body=json.dumps(data).encode() if data is not None else None
        headers={"Content-Type":"application/json"} if body else {}
        req=urllib.request.Request(origin+path,body,headers,method=method)
        try:
            with opener.open(req,timeout=10) as r:
                return json.loads(r.read()).get("value")
        except urllib.error.HTTPError as error:
            value = json.loads(error.read(8192)).get("value", {})
            message = value.get("message", "").splitlines()[0:1]
            raise RuntimeError(f"Local WebDriver {method}: {value.get('error', error.code)} {message}") from None
    def js(script):
        return wd("POST","/session/"+sid+"/execute/sync",{"script":script,"args":[]})
    def verify_driver():
        try:
            return wd("GET","/status").get("ready")
        except OSError:
            return False
    with (work/"watch.stdout").open("wb") as stdout, (work/"watch.stderr").open("wb") as stderr:
        try:
            driver=subprocess.Popen([str(edgedriver),f"--port={driver_port}","--allowed-ips=127.0.0.1"],
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            eventually(verify_driver,"stock EdgeDriver not ready")
            session=wd("POST","/session",{"capabilities":{"alwaysMatch":{"browserName":"MicrosoftEdge",
                       "ms:edgeOptions":{"binary":str(edge),"args":FLAGS+["--user-data-dir="+str(work/"edge-profile")]}}}})
            sid=session["sessionId"]
            need(session["capabilities"].get("browserName","").lower()=="microsoftedge","not stock Edge")
            wd("POST","/session/"+sid+"/url",{"url":f"http://127.0.0.1:{server.server_port}/"})
            eventually(lambda:js("return v.readyState >= 2 && v.duration===16"),"real 16s H264 fixture did not load")
            element=wd("POST","/session/"+sid+"/element",{"using":"css selector","value":"#play"})
            eid=element["element-6066-11e4-a52e-4f735466cecf"]
            def play():
                wd("POST",f"/session/{sid}/element/{eid}/click",{})
            play()
            ids=eventually(players,"Edge published no real GSMTC session",12)
            need(len(ids)==1,"ambiguous Windows source app ID")
            player=next(iter(ids))
            need(not any(ord(ch)<32 for ch in player),"invalid emitted app ID")
            print("Selected Edge GSMTC app ID", player, flush=True)
            js("v.pause();v.currentTime=0;return true")
            watch=subprocess.Popen([str(tool),"watch",str(db),player],
                creationflags=subprocess.CREATE_NEW_CONSOLE,stdout=stdout,stderr=stderr)
            eventually(lambda:f"Tracking only {player}." in (work/"watch.stdout").read_text(encoding="utf-8",errors="replace"),
                       "packaged watcher did not opt in exact player")
            play()
            try:
                eventually(lambda:verify_db(db)[0][0]["watched"]==1,"no real completion from independently playing Edge",22)
            except RuntimeError:
                rows, journal, sessions = verify_db(db)
                print("Browser fixture", js("return {paused:v.paused, ended:v.ended, duration:v.duration, seconds:v.currentTime, rate:v.playbackRate, title:document.title}"), flush=True)
                print("Synthetic media", [{k:m[k] for k in ("id","title","season","episode","duration_ms","viewed_ms","watched")} for m in rows], flush=True)
                print("Synthetic session", sessions, "journal_actions", [j["action"] for j in journal], flush=True)
                print("Watch reported error:", (work/"watch.stderr").read_text(encoding="utf-8",errors="replace")[:900], flush=True)
                raise
            js("window.choose(2);return true")
            play()
            eventually(lambda:0 < verify_db(db)[0][1]["viewed_ms"] < 5000,"second episode has no independent coverage",7)
            js("v.pause();return true")
            time.sleep(.5)
            before=verify_db(db)[0][1]["viewed_ms"]
            js("v.currentTime=13;return true")
            time.sleep(1.2)
            after=verify_db(db)[0][1]["viewed_ms"]
            need(0<=after-before<=750,"paused seek caused new coverage")
            wd("DELETE","/session/"+sid)
            sid=""
            eventually(lambda:not players(),"Edge media session did not disappear")
            subprocess.run([sys.executable,__file__,"--stop-main",str(watch.pid)],
                           check=True,creationflags=subprocess.CREATE_NO_WINDOW,timeout=8)
            need(watch.wait(timeout=12)==0,"packaged watcher did not stop normally")
            output=cli("list",db)
            rows,journal,sessions=verify_db(db)
            need([(m["title"],m["season"],m["episode"]) for m in rows]==[(TITLE,1,1),(TITLE,1,2)],
                 "reopened library episode identities differ")
            need(rows[0]["watched"] and not rows[1]["watched"] and rows[1]["viewed_ms"]<8000,
                 "coverage incorrectly attributed across episodes")
            need([(j["media_id"],j["action"]) for j in journal]==[(rows[0]["id"],0),(rows[0]["id"],1),(rows[1]["id"],0)],
                 "extra or missing durable watch journal entries")
            need(not any(x["playing"] for x in sessions),"retained active player after stop")
            rec={"source_commit":SOURCE,"package":label,"exe_sha256":hashlib.sha256(tool.read_bytes()).hexdigest(),
                 "fixture_sha256":FIXTURE,"fixture_is_synthetic":True,"app_id":player,"browser":"Microsoft Edge",
                 "browser_version":session["capabilities"].get("browserVersion"),"package_cli_exit":watch.returncode,
                 "paused_seek_added_ms":after-before,"episode_coverage_ms":[r["viewed_ms"] for r in rows],
                 "journal_actions":[r["action"] for r in journal],"reopened_db":bool(output),
                 "gui_interaction_tested":False,"provider_tested":False}
            (work/"receipt.json").write_text(json.dumps(rec,indent=2),encoding="utf-8")
            print("MIRUSYNC_PACKAGED_EDGE_CLI_PASS",label)
        finally:
            if sid:
                with suppress(Exception):
                    wd("DELETE","/session/"+sid)
            for p in (watch,driver):
                if p and p.poll() is None:
                    p.terminate()
                    p.wait(timeout=8)
            server.shutdown()
            server.server_close()
if __name__=="__main__":
    need(os.name=="nt" and os.environ.get("GITHUB_ACTIONS")=="true" and
         os.environ.get("RUNNER_ENVIRONMENT")=="github-hosted","isolate on hosted Windows only")
    if len(sys.argv)==3 and sys.argv[1]=="--stop-main":
        # Only invoked by the owned watch process lifecycle above.
        ctrl_c_only_own_console(int(sys.argv[2]))
    else:
        p=argparse.ArgumentParser()
        for arg in ("tool","fixture","edge","edgedriver","case-root"):
            p.add_argument("--"+arg,type=Path,required=True)
        p.add_argument("--label",choices=("setup","portable"),required=True)
        a=p.parse_args()
        case=a.case_root.resolve(strict=True)
        temp=Path(os.environ["RUNNER_TEMP"]).resolve(strict=True)
        need(case!=temp and case.is_relative_to(temp),"case-root must be contained in runner temp")
        test(a.tool.resolve(strict=True),a.fixture.resolve(strict=True),a.edge.resolve(strict=True),
             a.edgedriver.resolve(strict=True),case,a.label)

