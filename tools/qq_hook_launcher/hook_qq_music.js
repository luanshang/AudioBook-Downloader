const TARGET_DLL = "QQMusicCommon.dll";

// Frida 17 移除了静态 Module.findExportByName(moduleName, symbol)，
// 改为 Process.getModuleByName(name).findExportByName(symbol)。
// 这里同时兼容两种 API，并明确报错而不是静默返回 null。
function findExport(symbol) {
  try {
    var mod = Process.getModuleByName(TARGET_DLL);
    var addr = mod.findExportByName(symbol);
    if (addr !== null && addr !== undefined) return addr;
  } catch (e) {
    // 模块未加载等情况，交由下面的兜底与最终检查处理
  }
  if (typeof Module.findExportByName === "function") {
    var legacy = Module.findExportByName(TARGET_DLL, symbol);
    if (legacy !== null && legacy !== undefined) return legacy;
  }
  throw new Error("无法在 " + TARGET_DLL + " 中找到导出符号 " + symbol);
}

var EncAndDesMediaFileConstructorAddr = findExport(
  "??0EncAndDesMediaFile@@QAE@XZ"
);

var EncAndDesMediaFileDestructorAddr = findExport(
  "??1EncAndDesMediaFile@@QAE@XZ"
);

var EncAndDesMediaFileOpenAddr = findExport(
  "?Open@EncAndDesMediaFile@@QAE_NPB_W_N1@Z"
);

var EncAndDesMediaFileGetSizeAddr = findExport(
  "?GetSize@EncAndDesMediaFile@@QAEKXZ"
);

var EncAndDesMediaFileReadAddr = findExport(
  "?Read@EncAndDesMediaFile@@QAEKPAEK_J@Z"
);

var EncAndDesMediaFileConstructor = new NativeFunction(
  EncAndDesMediaFileConstructorAddr,
  "pointer",
  ["pointer"],
  "thiscall"
);

var EncAndDesMediaFileDestructor = new NativeFunction(
  EncAndDesMediaFileDestructorAddr,
  "void",
  ["pointer"],
  "thiscall"
);

var EncAndDesMediaFileOpen = new NativeFunction(
  EncAndDesMediaFileOpenAddr,
  "bool",
  ["pointer", "pointer", "bool", "bool"],
  "thiscall"
);

var EncAndDesMediaFileGetSize = new NativeFunction(
  EncAndDesMediaFileGetSizeAddr,
  "uint32",
  ["pointer"],
  "thiscall"
);

var EncAndDesMediaFileRead = new NativeFunction(
  EncAndDesMediaFileReadAddr,
  "uint",
  ["pointer", "pointer", "uint32", "uint64"],
  "thiscall"
);

rpc.exports = {
  decrypt: function (srcFileName, tmpFileName) {
    console.log("Decrypting file:", srcFileName);

    var EncAndDesMediaFileObject = Memory.alloc(0x28);
    EncAndDesMediaFileConstructor(EncAndDesMediaFileObject);

    var tmpFile;
    try {
      var fileNameUtf16 = Memory.allocUtf16String(srcFileName);
      if (!EncAndDesMediaFileOpen(EncAndDesMediaFileObject, fileNameUtf16, 1, 0)) {
        throw new Error("Cannot open encrypted audio");
      }

      var fileSize = EncAndDesMediaFileGetSize(EncAndDesMediaFileObject);
      if (!fileSize) throw new Error("Encrypted audio is empty");
      var chunkSize = 1024 * 1024;
      var buffer = Memory.alloc(chunkSize);
      tmpFile = new File(tmpFileName, "wb");

      for (var offset = 0; offset < fileSize;) {
        var length = Math.min(chunkSize, fileSize - offset);
        var read = EncAndDesMediaFileRead(EncAndDesMediaFileObject, buffer, length, offset);
        if (read <= 0 || read > length) throw new Error("Audio read failed at " + offset);
        tmpFile.write(buffer.readByteArray(read));
        offset += read;
      }
    } finally {
      try {
        if (tmpFile) tmpFile.close();
      } finally {
        EncAndDesMediaFileDestructor(EncAndDesMediaFileObject);
      }
    }
  },
};
