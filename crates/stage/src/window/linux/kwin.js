// Runs in KWin, the window manager of KDE, for as long as anone does. It tells anone where windows are, and nothing else of them.
// Plasma 5 and 6 have other names for some things.
const SERVICE = "@service@", PID = @pid@;
const isNew = workspace.windowList !== undefined;

// Anone takes this away when it ends. If it could not, this falls silent by itself.
let unanswered = 0, since = 0;
const send = (method, ...what) => {
    if (unanswered > 200 && Date.now() - since > 30000) return;
    if (unanswered++ === 0) since = Date.now();
    callDBus(SERVICE, "/desk", "dev.tetra_mix.anone.Desk", method, ...what, () => { unanswered = 0; });
};

// An ID is a UUID there.
const hash = (text) => {
    let high = 0, low = 0;
    for (let i = 0; i < text.length; i++) {
        low = (low * 31 + text.charCodeAt(i)) % 4294967291;
        high = (high * 37 + text.charCodeAt(i)) % 1048573;
    }
    return high * 4294967296 + low;
};
const at = (rect) => [rect.x, rect.y, rect.width, rect.height];
const isHere = (window) => {
    if (window.minimized || window.deleted) return false;
    if (isNew) return window.desktops.length === 0 || window.desktops.some((desktop) => desktop.id === workspace.currentDesktop.id);
    return window.desktop === -1 || window.desktop === workspace.currentDesktop;
};
const inOrder = () => isNew
    ? Array.from(workspace.stackingOrder).reverse()
    : workspace.clientList().sort((a, b) => b.stackingOrder - a.stackingOrder);
const areas = () => {
    if (isNew) {
        return workspace.screenOrder.map((screen) => at(workspace.clientArea(KWin.MaximizeArea, screen, workspace.currentDesktop)));
    }
    const all = [];
    for (let i = 0; i < workspace.numScreens; i++) {
        all.push(at(workspace.clientArea(KWin.MaximizeArea, i, workspace.currentDesktop)));
    }
    return all;
};

const tell = () => {
    const all = inOrder().filter((window) => (window.normalWindow || window.dialog) && isHere(window));
    const windows = all.filter((window) => window.pid !== PID)
        .map((window) => ({ id: hash(String(window.internalId)), at: at(window.frameGeometry), full: window.fullScreen }));
    const own = all.filter((window) => window.pid === PID)
        .map((window) => ({ title: window.caption, at: at(window.frameGeometry) }));
    send("Tell", JSON.stringify({ windows, own, areas: areas() }));
};

const follow = (window) => {
    for (const name of ["frameGeometryChanged", "minimizedChanged", "clientMinimized", "clientUnminimized", "fullScreenChanged",
        "desktopsChanged", "desktopChanged", "captionChanged"]) {
        if (window[name] && window[name].connect) window[name].connect(tell);
    }
};
const on = (names, then) => {
    for (const name of names) if (workspace[name] && workspace[name].connect) workspace[name].connect(then);
};
(isNew ? workspace.windowList() : workspace.clientList()).forEach(follow);
on(["windowAdded", "clientAdded"], (window) => { follow(window); tell(); });
on(["windowRemoved", "clientRemoved", "windowActivated", "clientActivated", "currentDesktopChanged", "screensChanged",
    "numberScreensChanged", "virtualScreenGeometryChanged"], tell);

// Often enough for the eyes of a mascot, and not as often as the mouse tells.
const pause = new QTimer();
pause.interval = 30;
pause.singleShot = true;
let hasMoved = false;
const point = () => {
    hasMoved = false;
    pause.start();
    send("Point", Math.round(workspace.cursorPos.x), Math.round(workspace.cursorPos.y));
};
pause.timeout.connect(() => { if (hasMoved) point(); });
on(["cursorPosChanged"], () => {
    if (pause.active) hasMoved = true;
    else point();
});
tell();
