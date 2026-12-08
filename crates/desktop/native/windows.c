#define UNICODE
#define _UNICODE
#include <windows.h>
#include <shellapi.h>
#include <wchar.h>
extern void ko_schedule(void);
extern int ko_update_status(void);
extern int ko_updates_configured(void);
extern void ko_shutdown(void);
extern int ko_resident_ready(void);

#define TRAY (WM_APP+1)
#define CHECK 101
#define STARTUP 102
#define QUIT 103
#define TRAY_RETRY 2
#define READY (WM_APP+2)
static BOOL ready_posted;
static unsigned tray_attempts;
static UINT taskbar_created;
static NOTIFYICONDATAW icon;
static PVOID volatile resident_window;

int ko_native_request_quit(void) {
    HWND wnd = (HWND)InterlockedCompareExchangePointer(&resident_window,NULL,NULL);
    return wnd && PostMessageW(wnd,WM_CLOSE,0,0);
}

static const wchar_t *run_key = L"Software\\Microsoft\\Windows\\CurrentVersion\\Run";
static const wchar_t *value_name = L"ko-eng";
static int command(wchar_t *out, size_t cap) {
    wchar_t path[260];
    DWORD n = GetModuleFileNameW(NULL, path, 260);
    if (!n || n >= 260) return 0;
    int written = swprintf(out, cap, L"\"%ls\" --resident", path);
    return written > 0 && (size_t)written < cap;
}
// Returns 1 registered, 0 not registered, -1 error. No machine-wide registration.
int ko_native_autostart(int action) {
    HKEY key;
    LONG error;
    wchar_t desired[260], actual[260];
    DWORD type = 0, bytes = sizeof(actual);
    if (action == 1) {
        if (!command(desired, 260)) return -1;
        error = RegCreateKeyExW(HKEY_CURRENT_USER, run_key, 0, NULL, 0, KEY_SET_VALUE, NULL, &key, NULL);
        if (error != ERROR_SUCCESS) return -1;
        error = RegSetValueExW(key, value_name, 0, REG_SZ, (const BYTE*)desired, (DWORD)((wcslen(desired)+1)*sizeof(wchar_t)));
        RegCloseKey(key);
        return error == ERROR_SUCCESS ? 1 : -1;
    }
    if (action == 0) {
        error = RegOpenKeyExW(HKEY_CURRENT_USER, run_key, 0, KEY_SET_VALUE, &key);
        if (error == ERROR_FILE_NOT_FOUND) return 0;
        if (error != ERROR_SUCCESS) return -1;
        error = RegDeleteValueW(key, value_name);
        RegCloseKey(key);
        return error == ERROR_SUCCESS || error == ERROR_FILE_NOT_FOUND ? 0 : -1;
    }
    error = RegOpenKeyExW(HKEY_CURRENT_USER, run_key, 0, KEY_QUERY_VALUE, &key);
    if (error == ERROR_FILE_NOT_FOUND) return 0;
    if (error != ERROR_SUCCESS) return -1;
    error = RegQueryValueExW(key, value_name, NULL, &type, (BYTE*)actual, &bytes);
    RegCloseKey(key);
    if (error == ERROR_FILE_NOT_FOUND) return 0;
    if (error != ERROR_SUCCESS || type != REG_SZ || bytes < sizeof(wchar_t) || bytes % sizeof(wchar_t) || bytes > sizeof(actual)) return -1;
    size_t count = bytes / sizeof(wchar_t);
    if (actual[count-1] != 0 || wcslen(actual) != count-1) return -1;
    return command(desired,260) && wcscmp(actual,desired)==0 ? 1 : 0;
}

static const wchar_t *update_label(void) {
    switch (ko_update_status()) {
        case 0: return L"Updates: current";
        case 1: return L"Updates: new version available";
        case 2: return L"Updates: check failed";
        case 3: return L"Updates: checking...";
        case 4: return L"Updates: release key not configured";
        default: return L"Updates: not checked";
    }
}
static void menu(HWND wnd) {
    HMENU m = CreatePopupMenu();
    if (!m) return;
    AppendMenuW(m, MF_STRING|MF_GRAYED, 0, update_label());
    AppendMenuW(m, MF_STRING | ((!ko_updates_configured() || ko_update_status()==3) ? MF_GRAYED : 0), CHECK, L"Check for updates");
    int registered = ko_native_autostart(-1);
    AppendMenuW(m, MF_STRING | (registered==1 ? MF_CHECKED : 0) | (registered<0 ? MF_GRAYED : 0), STARTUP, L"Start at login");
    AppendMenuW(m, MF_SEPARATOR, 0, NULL);
    AppendMenuW(m, MF_STRING, QUIT, L"Quit ko-eng");
    POINT p;
    GetCursorPos(&p);
    SetForegroundWindow(wnd);
    UINT cmd = TrackPopupMenu(m, TPM_RETURNCMD|TPM_RIGHTBUTTON, p.x, p.y, 0, wnd, NULL);
    DestroyMenu(m);
    PostMessageW(wnd, WM_NULL, 0, 0);
    if (cmd==CHECK) ko_schedule();
    if (cmd==STARTUP && registered>=0 && ko_native_autostart(registered ? 0 : 1)<0)
        MessageBoxW(wnd,L"Could not change login startup registration.",L"ko-eng",MB_OK|MB_ICONERROR);
    if (cmd==QUIT) DestroyWindow(wnd);
}
static BOOL ensure_tray(HWND wnd) {
    if (Shell_NotifyIconW(NIM_ADD,&icon) || Shell_NotifyIconW(NIM_MODIFY,&icon)) {
        KillTimer(wnd,TRAY_RETRY);
        tray_attempts=0;
        if (!ready_posted) {
            if (!PostMessageW(wnd,READY,0,0)) { DestroyWindow(wnd); return FALSE; }
            ready_posted=TRUE;
        }
        return TRUE;
    }
    if (++tray_attempts>=20 || !SetTimer(wnd,TRAY_RETRY,3000,NULL)) {
        DestroyWindow(wnd);
        return FALSE;
    }
    return TRUE;
}
static LRESULT CALLBACK window_proc(HWND wnd, UINT msg, WPARAM wp, LPARAM lp) {
    if (taskbar_created && msg==taskbar_created) {
        tray_attempts=0;
        ensure_tray(wnd);
        return 0;
    }
    switch(msg) {
        case READY:
            if (!ko_resident_ready()) DestroyWindow(wnd);
            return 0;
        case TRAY:
            if (lp==WM_RBUTTONUP || lp==WM_LBUTTONUP || lp==WM_CONTEXTMENU) menu(wnd);
            return 0;
        case WM_TIMER:
            if (wp==TRAY_RETRY) ensure_tray(wnd);
            return 0;
        case WM_DESTROY:
            InterlockedExchangePointer(&resident_window,NULL);
            KillTimer(wnd,TRAY_RETRY);
            ko_shutdown();
            Shell_NotifyIconW(NIM_DELETE,&icon);
            PostQuitMessage(0);
            return 0;
    }
    return DefWindowProcW(wnd,msg,wp,lp);
}
int ko_native_run(void) {
    HINSTANCE instance = GetModuleHandleW(NULL);
    WNDCLASSW cls = {0};
    cls.lpfnWndProc = window_proc;
    cls.hInstance = instance;
    cls.lpszClassName = L"ko-eng-resident";
    if (!RegisterClassW(&cls)) return 2;
    HWND wnd = CreateWindowExW(0,cls.lpszClassName,L"ko-eng",WS_OVERLAPPED,0,0,0,0,NULL,NULL,instance,NULL);
    if (!wnd) return 2;
    InterlockedExchangePointer(&resident_window,wnd);
    taskbar_created = RegisterWindowMessageW(L"TaskbarCreated");
    icon.cbSize = sizeof(icon);
    icon.hWnd = wnd;
    icon.uID = 1;
    icon.uFlags = NIF_MESSAGE|NIF_ICON|NIF_TIP;
    icon.uCallbackMessage = TRAY;
    icon.hIcon = LoadIconW(NULL,IDI_APPLICATION);
    wcscpy(icon.szTip,L"ko-eng");
    if (!ensure_tray(wnd)) return 2;
    MSG message;
    BOOL result;
    while ((result=GetMessageW(&message,NULL,0,0))>0) { TranslateMessage(&message); DispatchMessageW(&message); }
    return result<0 ? 2 : 0;
}
