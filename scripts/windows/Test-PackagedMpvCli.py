"""Read-only-account qualification of one approved public-domain episode on hosted Windows."""
import argparse, ctypes, ctypes.wintypes as wt, hashlib, json, os, queue, re, sqlite3
import subprocess as sp, sys, threading, time, uuid
from contextlib import suppress
from pathlib import Path

SOURCE = "1fdb0000b97a87b8b14f302806f6ae55032ea854"
FILE = "6d9b77e10c950d5f4089107dddf100c45a335a99cb7d1b2db2fee3a855b8be96"
MPV_ZIP = "8dd69cbab079086765fa5d873c09513b2834b85d146c1301718a757e8c0595ef"
TITLE = "Superman (1941) S01E01"
WINDOW = "MiruSync owned mpv video witness"
def need(ok, why):
    if not ok:
        raise RuntimeError(why)
def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()
def until(fn, msg, seconds):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        result = fn()
        if result:
            return result
        time.sleep(.20)
    raise RuntimeError(msg)
def visible_video_window(pid):
    user32 = ctypes.windll.user32
    callback_t = ctypes.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    user32.EnumWindows.argtypes = (callback_t, wt.LPARAM)
    user32.EnumWindows.restype = wt.BOOL
    user32.GetWindowThreadProcessId.argtypes = (wt.HWND, ctypes.POINTER(wt.DWORD))
    user32.IsWindowVisible.argtypes = (wt.HWND,)
    user32.GetWindowTextW.argtypes = (wt.HWND, wt.LPWSTR, ctypes.c_int)
    user32.GetClientRect.argtypes = (wt.HWND, ctypes.POINTER(wt.RECT))
    matches = []
    @callback_t
    def visitor(hwnd, ignored):
        owner = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd):
            title = ctypes.create_unicode_buffer(256)
            user32.GetWindowTextW(hwnd, title, len(title))
            rect = wt.RECT()
            if title.value == WINDOW and user32.GetClientRect(hwnd, ctypes.byref(rect)):
                if rect.right-rect.left >= 160 and rect.bottom-rect.top >= 120:
                    matches.append([rect.right-rect.left, rect.bottom-rect.top])
        return True
    user32.EnumWindows(visitor, 0)
    return matches[0] if len(matches) == 1 else None

class Pipe:
    def __init__(self, name):
        self.f = open(name, "r+b", buffering=0)
        self.requests, self.seq = queue.Queue(), 0
        threading.Thread(target=self._worker, daemon=True).start()
    def _worker(self):
        # A synchronous Windows pipe handle must not have a pending read
        # while a second thread tries to write. One worker owns both directions.
        while True:
            seq, cmd, reply = self.requests.get()
            try:
                self.f.write((json.dumps({"command":cmd,"request_id":seq})+"\n").encode())
                while True:
                    line = self.f.readline(1_048_576)
                    if not line:
                        raise EOFError("mpv closed its IPC pipe")
                    response = json.loads(line)
                    if response.get("request_id")==seq:
                        reply.put(response)
                        break
            except (OSError, ValueError, EOFError) as exc:
                reply.put(exc)
                return
    def cmd(self, *cmd, optional=False):
        self.seq += 1
        reply = queue.Queue(maxsize=1)
        self.requests.put((self.seq, cmd, reply))
        try:
            r = reply.get(timeout=8)
        except queue.Empty:
            raise TimeoutError(f"mpv IPC timed out while handling {cmd[0]}") from None
        if isinstance(r, Exception):
            raise r
        if optional and r.get("error") in ("property unavailable","property not found"):
            return None
        need(r.get("error")=="success", f"mpv rejected {cmd[0]}: {r.get('error')}")
        return r.get("data")
    def prop(self, name, optional=False):
        return self.cmd("get_property", name, optional=optional)

def main(a):
    need(os.name=="nt" and os.environ.get("GITHUB_ACTIONS")=="true" and
         os.environ.get("RUNNER_ENVIRONMENT")=="github-hosted","hosted Windows only")
    tmp = Path(os.environ["RUNNER_TEMP"]).resolve(strict=True)
    work = a.work.resolve()
    need(work!=tmp and work.is_relative_to(tmp) and not work.exists(),"fresh runner-temp workspace required")
    work.mkdir()
    tool, mpv, media, helper = [p.resolve(strict=True) for p in (a.tool,a.mpv,a.media,a.stop_helper)]
    need(tool.name.lower()=="miru-tool.exe" and mpv.name.lower()=="mpv.exe","unexpected executable")
    need((tool.parent/"BUILD.md").read_text(encoding="utf-8-sig").splitlines().count("Source commit: "+SOURCE)==1,
         "unexpected candidate lineage")
    need(re.fullmatch(r"[0-9a-f]{64}",a.tool_sha256) and digest(tool)==a.tool_sha256,"wrong packaged CLI bytes")
    need(re.fullmatch(r"[0-9a-f]{64}",a.mpv_sha256) and digest(mpv)==a.mpv_sha256,"wrong extracted player bytes")
    need(media.stat().st_size==45224702 and digest(media)==FILE,"wrong Superman S01E01 bytes")
    db = work/"library.sqlite"
    def cli(*args):
        return sp.run([str(tool),*map(str,args)],check=True,capture_output=True,text=True,encoding="utf-8",timeout=20).stdout.strip()
    def players():
        return set(cli("players").splitlines())-{""}
    need(not players(),"existing GSMTC session defeats player attribution")
    print("MIRU_MPV_STAGE: exact package, player, and episode verified", flush=True)
    need("90%" in cli("threshold",db,90),"90% threshold not installed in disposable DB")
    need(not cli("list",db),"disposable DB was not empty")
    name = "\\\\.\\pipe\\MiruSyncMpvWitness-"+uuid.uuid4().hex
    mpv_log, now, err = (work/"mpv.log",work/"watch.out",work/"watch.err")
    p = w = ipc = None
    def obtain():
        try:
            return Pipe(name)
        except OSError:
            need(p.poll() is None,"mpv died before IPC startup")
    try:
        with open(mpv_log,"wb") as log, open(now,"wb") as out, open(err,"wb") as errors:
            p = sp.Popen([str(mpv),"--no-config","--load-scripts=no","--idle=no","--pause","--speed=1",
                          "--media-controls=yes","--keep-open=yes","--force-window=yes","--input-default-bindings=no",
                          "--title="+WINDOW,"--force-media-title="+TITLE,"--input-ipc-server="+name,
                          "--",str(media)],cwd=mpv.parent,stdout=log,stderr=sp.STDOUT,
                         creationflags=sp.CREATE_NEW_CONSOLE)
            ipc = until(obtain,"mpv named pipe unavailable",20)
            print("MIRU_MPV_STAGE: opened mpv pipe", flush=True)
            dims = until(lambda: visible_video_window(p.pid) if ipc.prop("vo-configured",True) else None,
                         "did not observe configured VO with visible owned video window",25)
            need(ipc.prop("media-title")==TITLE and ipc.prop("pause") is True,"wrong starting player state")
            version = ipc.prop("mpv-version")
            print("MIRU_MPV_STAGE: mpv runtime version", repr(version), flush=True)
            need(isinstance(version, str) and re.fullmatch(r"(?:mpv\s+)?v?0\.42\.0(?:[-+][A-Za-z0-9.-]+)?",version.strip()) is not None,"unexpected mpv runtime version")
            duration = ipc.prop("duration")
            need(620 <= duration <= 622 and ipc.prop("time-pos")<1,"media not at original start or wrong duration")
            ids = until(players,"standalone mpv exposed no Windows media session while paused",20)
            need(len(ids)==1,"ambiguous Windows app IDs after isolated mpv launch")
            player = next(iter(ids))
            need(player and not any(ord(ch)<32 for ch in player),"invalid app ID")
            w = sp.Popen([str(tool),"watch",str(db),player],creationflags=sp.CREATE_NEW_CONSOLE,stdout=out,stderr=errors)
            until(lambda:w.poll() is None and f"Tracking only {player}." in now.read_text(encoding="utf-8",errors="replace"),
                  "packaged watcher failed to select only the observed ID",20)
            need(players()=={player},"media session changed before unpause")
            print("MIRU_MPV_STAGE: visible player and single-app watcher ready", flush=True)
            t0, high, sampled = time.monotonic(), 0.0, 0
            video_samples = []
            ipc.cmd("set_property","pause",False)
            while not ipc.prop("eof-reached",True):
                end = time.monotonic()-t0
                need(p.poll() is None and w.poll() is None,"player or watcher exited before natural EOF")
                need(end < duration+70,"player did not reach EOF before generous deadline")
                pos = ipc.prop("time-pos",True)
                if pos is not None:
                    need(pos>=high-.75 and pos<=end+3,"timeline rewound or jumped forward")
                    high=max(high,pos)
                    sampled+=1
                    if len(video_samples)<2 and pos>=(8,68)[len(video_samples)]:
                        frame=work/f"public-frame-{len(video_samples)+1}.png"
                        ipc.cmd("screenshot-to-file",str(frame),"video")
                        png=frame.read_bytes()
                        need(len(png)>1024 and png[:8]==b"\x89PNG\r\n\x1a\n","mpv did not produce a decoded PNG frame")
                        video_samples.append({"second":round(pos,2),"sha256":hashlib.sha256(png).hexdigest()})
                need(abs(ipc.prop("speed")-1)<.00001,"unexpected playback rate")
                time.sleep(1)
            elapsed = time.monotonic()-t0
            need(len(video_samples)==2 and video_samples[0]["sha256"]!=video_samples[1]["sha256"],
                 "could not read two distinct decoded frames")
            need(elapsed>=duration-3 and high>=duration-7 and sampled>=int(duration*.6),"not enough real 1x playback evidence")
            with suppress(OSError, ValueError, EOFError):
                ipc.cmd("quit")
            need(p.wait(timeout=15)==0,"mpv did not close normally")
            until(lambda:not players(),"mpv GSMTC session did not disappear",20)
            sp.run([sys.executable,str(helper),"--stop-main",str(w.pid)],check=True,timeout=12,
                   creationflags=sp.CREATE_NO_WINDOW)
            need(w.wait(timeout=15)==0,"packaged watch did not exit cleanly")
        print("MIRU_MPV_STAGE: stopped; verifying durable library", flush=True)
        listing = cli("list",db)
        with sqlite3.connect(db.as_uri()+"?mode=ro",uri=True,timeout=5) as c:
            need(c.execute("pragma quick_check").fetchone()[0]=="ok","reopened DB integrity check failed")
            rows=c.execute("select id,title,kind,year,season,episode,duration_ms,viewed_ms,watched,watching,pass,manual_hold,pass_completed from media").fetchall()
            need(len(rows)==1,"not exactly one durable media row")
            mid,title,kind,year,season,episode,dur,viewed,watched,watching,passed,manual,completed=rows[0]
            need((title,kind,year,season,episode)==("Superman",2,1941,1,1),"wrong durable media identity")
            print("MIRU_MPV_LIBRARY_DIAGNOSTIC", json.dumps({"duration_ms":dur,"viewed_ms":viewed,"watched":watched,"ever_watching":watching,"pass_index":passed,"manual_hold":manual,"pass_completed":completed}),flush=True)
            # `media.watching` is sticky after first play. `sessions.playing`
            # below, not the history bit, proves it is no longer playing.
            need(abs(dur-duration*1000)<=2000 and viewed*100>=90*dur and viewed<=dur and (watched,watching,passed,manual,completed)==(1,1,1,0,1),
                 "wrong durable coverage, manual credit, pass, or playing state")
            events=[i[0] for i in c.execute("select action from journal where media_id=? order by id",(mid,))]
            need(events==[0,1] and c.execute("select count(*) from journal").fetchone()[0]==2,"wrong or extra durable events")
            need(c.execute("select count(*) from sessions where playing=1").fetchone()[0]==0,"active session remained after stop")
            union=c.execute("select coalesce(sum(end_ms-start_ms),0) from intervals where media_id=? and pass=1",(mid,)).fetchone()[0]
            need(union==viewed and "\twatched\t" in listing and "Superman" in listing,"persisted interval union or CLI readback mismatch")
        receipt={"source_commit":SOURCE,"package":"portable","tool_sha256":a.tool_sha256,
                 "mpv_version":version,"mpv_zip_sha256_required_from_caller":MPV_ZIP,"mpv_exe_sha256":a.mpv_sha256,
                 "media_sha256":FILE,"title":title,"season":season,"episode":episode,
                 "threshold":90,"video_window_dimensions":dims,"app_id":player,"timeline_samples":sampled,"decoded_frame_samples":video_samples,
                 "elapsed_seconds":round(elapsed,3),"native_duration_ms":dur,"viewed_ms":viewed,
                 "stop_drained":True,"journal_actions":events,"durable_library":True,
                 "desktop_ui_tested":False,"provider_tested":False}
        (work/"receipt.json").write_text(json.dumps(receipt,indent=2)+"\n",encoding="utf-8")
        print("MIRUSYNC_PACKAGED_MPV_CLI_PASS",json.dumps(receipt),flush=True)
    finally:
        for proc in (w,p):
            if proc and proc.poll() is None:
                proc.kill()
                proc.wait(timeout=10)
        if ipc:
            with suppress(OSError):
                ipc.f.close()

if __name__=="__main__":
    p=argparse.ArgumentParser()
    for n in ("tool","mpv","media","work","stop-helper"):
        p.add_argument("--"+n,type=Path,required=True)
    for n in ("tool-sha256","mpv-sha256"):
        p.add_argument("--"+n,required=True)
    main(p.parse_args())
