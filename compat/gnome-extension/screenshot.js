const folders = ['白板下截图', 'PPT放映时截图', '其他截图'];

// The peer can label a capture, but never choose a filesystem path.
export function screenshotTarget({folder, stem}, now) {
    if (folder === undefined && stem === undefined)
        return {folder: '其他截图', stem: `${now()}_屏幕截图`};
    if (!folders.includes(folder) || typeof stem !== 'string' ||
        !/^\d{4}-\d{2}-\d{2}_\d{2}-\d{2}-\d{2}_.+/u.test(stem) ||
        /[\u0000-\u001f\u007f-\u009f\u202a-\u202e\u2066-\u2069<>:"/\\|?*]/u.test(stem) ||
        new TextEncoder().encode(stem).length > 230)
        throw new Error('截图分类或文件名无效');
    return {folder, stem};
}

function pictures(GLib) {
    const configured = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_PICTURES);
    const home = GLib.get_home_dir();
    if (configured && configured !== home) return configured;
    const local = GLib.build_filenamev([home, '图片']);
    const fallback = GLib.build_filenamev([home, 'Pictures']);
    return !GLib.file_test(local, GLib.FileTest.IS_DIR) && GLib.file_test(fallback, GLib.FileTest.IS_DIR)
        ? fallback : local;
}

// Wrap the GIO APIs locally instead of changing shared Shell prototypes.
function io(object, method, ...args) {
    return new Promise((resolve, reject) => {
        object[`${method}_async`](...args, 0, null, (source, result) => {
            try { resolve(source[`${method}_finish`](result)); } catch (e) { reject(e); }
        });
    });
}

export async function saveScreenshot(message, bytes, Gio, GLib) {
    const {folder, stem} = screenshotTarget(message,
        () => GLib.DateTime.new_now_local().format('%Y-%m-%d_%H-%M-%S'));
    const root = GLib.build_filenamev([pictures(GLib), 'Sidera截图']);
    for (const item of folders) {
        if (GLib.mkdir_with_parents(GLib.build_filenamev([root, item]), 0o700) !== 0)
            console.warn(`Sidera 无法创建截图目录：${item}`);
    }

    for (let i = 1; ; i++) {
        const suffix = i === 1 ? '' : `_${String(i).padStart(2, '0')}`;
        const path = GLib.build_filenamev([root, folder, `${stem}${suffix}.png`]);
        const file = Gio.File.new_for_path(path);
        let output;
        try {
            output = await io(file, 'create', Gio.FileCreateFlags.PRIVATE);
        } catch (e) {
            if (e.matches?.(Gio.IOErrorEnum, Gio.IOErrorEnum.EXISTS)) continue;
            throw e;
        }
        try {
            const flags = Gio.OutputStreamSpliceFlags;
            await io(output, 'splice', Gio.MemoryInputStream.new_from_bytes(bytes),
                flags.CLOSE_SOURCE | flags.CLOSE_TARGET);
            return path;
        } catch (e) {
            await io(file, 'delete').catch(() => {});
            throw e;
        }
    }
}
