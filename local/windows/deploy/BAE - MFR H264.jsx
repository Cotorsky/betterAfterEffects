// Run explicitly via File > Scripts. Applies to this render only.
// Keep MFR enabled. Keep the AEP, queue and effects intact. Restore temporary preferences.
(function () {
    function stop(message) {
        throw new Error("未开始导出。" + message);
    }

    function headroom() {
        // No file or layer names are passed to the shell. Read the memory
        // available to Windows and the first (render) adapter on this machine.
        try {
            var root = $.getenv("SystemRoot");
            if (!root || !/^[a-z]:\\[a-z0-9_ -]+$/i.test(root)) return null;
            var bin = root + "\\System32\\";
            var gpu = system.callSystem(bin + "nvidia-smi.exe -i 0 --query-gpu=memory.free --format=csv,noheader,nounits");
            var stats = system.callSystem(bin + 'typeperf.exe "\\Memory\\Available MBytes" "\\Memory\\Committed Bytes" "\\Memory\\Commit Limit" -sc 1');
            var row = /"(\d+)[.,]\d+","(\d+)[.,]\d+","(\d+)[.,]\d+"/.exec(stats);
            var card = /^\s*(\d+)\s*$/.exec(gpu);
            if (row || card) return {
                ram: row ? Math.min(Number(row[1]), Math.floor((Number(row[3]) - Number(row[2])) / 1048576)) : -1,
                gpu: card ? Number(card[1]) : -1
            };
        } catch (ignore) {}
        return null;
    }

    var doc = app.project;
    if (!doc) stop("请先打开工程。");
    var rq = doc.renderQueue;
    if (rq.rendering) stop("队列正在工作。");
    var job = null;
    for (var i = 1; i <= rq.numItems; ++i) {
        var item = rq.item(i);
        if (item.status !== RQItemStatus.QUEUED) continue;
        if (job) stop("请只勾选一个需要保护的 H.264 队列项。");
        job = item;
    }
    if (!job || job.numOutputModules !== 1) stop("请勾选一个单输出模块的 H.264 队列项。");
    var om = job.outputModule(1);
    var file = om.file;
    if (!file || !file.parent.exists || !/\.mp4$/i.test(file.name)) stop("请指定 MP4 输出位置。");
    if (file.exists) stop("目标文件已经存在，请改用新文件名。");
    var format = "";
    try { format = om.getSettings(GetSettingsFormat.STRING)["Format"] || ""; } catch (ignore) {}
    if (!/H\.?264/i.test(om.name + " " + format)) stop("请使用 H.264 输出模块。");
    if (om.postRenderAction !== PostRenderAction.NONE) stop("请将渲染后操作设为无。");
    if (typeof app.setMultiFrameRenderingConfig === "undefined") stop("此版本不支持临时多帧配置。");

    // CPU percentages, not frame counts. An already running MP4 cannot be
    // reconfigured here. Native effects handle scratch limits during the job.
    var free = headroom();
    var cpu = 35;
    if (free && ((free.ram >= 0 && free.ram < 49152) || (free.gpu >= 0 && free.gpu < 8192))) cpu = 20;
    if (free && ((free.ram >= 0 && free.ram < 24576) || (free.gpu >= 0 && free.gpu < 4096))) cpu = 15;
    // These two existing preferences have been exercised on the local
    // AE 27.0 host. Never create missing keys on a different installation.
    // Keep more conservative user values and restore changes on every exit.
    var changes = [];
    function limit(group, key, bound, automatic) {
        var prefs = app.preferences;
        if (!prefs || !prefs.havePref(group, key)) return;
        var saved = prefs.getPrefAsLong(group, key);
        if (saved !== automatic && saved <= bound) return;
        changes.push([group, key, saved]);
        prefs.savePrefAsLong(group, key, bound);
        if (prefs.getPrefAsLong(group, key) !== bound)
            stop("无法临时设置渲染资源上限。");
    }
    try {
        if (/^27\./.test(app.version)) {
            limit("Main Pref Section v2", "Pref_PURGE_EVERY_N_FRAMES", 96, 0);
            limit("Concurrent Frame Rendering", "Number of Concurrent Frame Renders", 2, -1);
        }
        app.setMultiFrameRenderingConfig(true, cpu);
        rq.render();
    } finally {
        var restoreFailed = false;
        while (changes.length) {
            var prev = changes.pop();
            try {
                app.preferences.savePrefAsLong(prev[0], prev[1], prev[2]);
                if (app.preferences.getPrefAsLong(prev[0], prev[1]) !== prev[2]) restoreFailed = true;
            } catch (err) { restoreFailed = true; }
        }
        if (restoreFailed) throw new Error("请检查 AE 首选项，临时渲染设置未能完全还原。");
    }
    if (job.status !== RQItemStatus.DONE) throw new Error("导出中止，请查看渲染队列。");
    // AE can report DONE even for an audio-only short MP4. Inspect the
    // video handler in the movie box, skipping the large media payload.
    function videoTrack(path) {
        path.encoding = "BINARY";
        if (!path.open("r")) return null;
        function number(bytes) {
            var n = 0;
            for (var i = 0; i < bytes.length; i++) n = n * 256 + bytes.charCodeAt(i);
            return n;
        }
        try {
            var pos = 0;
            for (var k = 0; k < 128 && pos + 8 <= path.length; k++) {
                if (!path.seek(pos, 0)) return null;
                var box = path.read(8), size = number(box.slice(0, 4)), header = 8;
                if (size === 1) { size = number(path.read(8)); header = 16; }
                if (size < header || pos + size > path.length) return null;
                if (box.slice(4) === "moov") {
                    if (size > 8388608) return null;
                    var moov = path.read(size - header);
                    return moov.indexOf("vide") >= 0 && (moov.indexOf("avc1") >= 0 || moov.indexOf("avc3") >= 0);
                }
                pos += size;
            }
            return null;
        } catch (ignored) { return null; }
        finally { path.close(); }
    }
    var hasVideo = videoTrack(new File(file.fsName));
    if (hasVideo === false) throw new Error("AE 报告完成，但 MP4 中没有检测到 H.264 视频轨。请检查输出模块和临时视频文件。");
    return "DONE MFR ON " + cpu + (free ? " RAM " + free.ram + " GPU " + free.gpu : " default") + " VIDEO " + hasVideo;
})();
