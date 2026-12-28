// The subclass is installed and removed on the Tauri window's owning thread.
#define UNICODE
#define _UNICODE
#define _WIN32_WINNT 0x0A00
#include <windows.h>
#include <commctrl.h>
#include <wtsapi32.h>
#include <stdio.h>

typedef void (*Signal)(int);
static LRESULT CALLBACK events(HWND h, UINT msg, WPARAM w, LPARAM l,
                               UINT_PTR id, DWORD_PTR data) {
    Signal signal = (Signal)data;
    if (msg == WM_DISPLAYCHANGE) signal(1);
    if (msg == WM_POWERBROADCAST && w == PBT_APMRESUMEAUTOMATIC) signal(2);
    if (msg == WM_TIMECHANGE || msg == WM_SETTINGCHANGE) signal(3);
    if (msg == WM_NCDESTROY) RemoveWindowSubclass(h, events, id);
    return DefSubclassProc(h, msg, w, l);
}
int wm_watch(HWND h, Signal signal) {
    if (signal) return SetWindowSubclass(h, events, 1, (DWORD_PTR)signal);
    RemoveWindowSubclass(h, events, 1);
    return 1;
}
int wm_available(void) {
    LPWSTR buffer = NULL;
    DWORD size = 0;
    if (!WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION,
                                   WTSSessionInfoEx, &buffer, &size)) return 0;
    WTSINFOEXW *info = (WTSINFOEXW *)buffer;
    int ok = size >= sizeof(*info) && info->Level == 1 &&
        info->Data.WTSInfoExLevel1.SessionState == WTSActive &&
        info->Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_UNLOCK;
    WTSFreeMemory(buffer);
    return ok;
}
// -1 queries our fixed registration, 0 removes it, 1 installs it.
int wm_login(int mode) {
    const wchar_t *path = L"Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const wchar_t *name = L"SoloDevAbu.WorkspaceManager";
    wchar_t exe[MAX_PATH], command[261], current[261] = {0};
    DWORD n = GetModuleFileNameW(NULL, exe, MAX_PATH);
    if (!n || n >= MAX_PATH || swprintf_s(command, 261, L"\"%ls\" --login", exe) < 0) return -1;
    DWORD size = sizeof(current);
    if (mode < 0) {
        LSTATUS result = RegGetValueW(HKEY_CURRENT_USER, path, name, RRF_RT_REG_SZ, NULL, current, &size);
        if (result == ERROR_FILE_NOT_FOUND) return 0;
        if (result != ERROR_SUCCESS) return -1;
        return wcscmp(command, current) == 0;
    }
    if (mode == 0) {
        LSTATUS result = RegDeleteKeyValueW(HKEY_CURRENT_USER, path, name);
        return result == ERROR_SUCCESS || result == ERROR_FILE_NOT_FOUND ? 0 : -1;
    }
    return RegSetKeyValueW(HKEY_CURRENT_USER, path, name, REG_SZ, command,
                            (DWORD)((wcslen(command)+1)*sizeof(wchar_t))) == ERROR_SUCCESS ? 1 : -1;
}
