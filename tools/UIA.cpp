// Native accessibility smoke test, deliberately separate from the product.
// The only window inspected is the one created by this process.
#include <windows.h>
#include <commctrl.h>
#include <UIAutomation.h>
#include <wrl/client.h>
#include <iostream>
#include <stdexcept>
#include <string>

using Microsoft::WRL::ComPtr;
using Element = ComPtr<IUIAutomationElement>;

static void check(HRESULT hr, const char* operation) {
    if (FAILED(hr)) {
        std::cerr << operation << " failed, HRESULT 0x" << std::hex
                  << static_cast<unsigned long>(hr) << '\n';
        throw std::runtime_error(operation);
    }
}

static void require(bool value, const char* message) {
    if (!value) throw std::runtime_error(message);
}

struct TestApp {
    PROCESS_INFORMATION process{};
    HWND window{};
    TestApp(const wchar_t* exe, const wchar_t* data, bool german) {
        std::wstring command = std::wstring(L"\"") + exe + (german ? L"\" --lang=de \"" : L"\" --lang=en \"") + data + L"\"";
        STARTUPINFOW start{};
        start.cb = sizeof start;
        start.dwFlags = STARTF_USESHOWWINDOW;
        start.wShowWindow = SW_SHOWNORMAL;
        require(CreateProcessW(exe, command.data(), nullptr, nullptr, FALSE, 0, nullptr,
                               nullptr, &start, &process) != FALSE, "CreateProcess");
        CloseHandle(process.hThread);
    }
    TestApp(const TestApp&) = delete;
    TestApp& operator=(const TestApp&) = delete;
    static BOOL CALLBACK locate(HWND candidate, LPARAM context) {
        auto self = reinterpret_cast<TestApp*>(context);
        DWORD pid = 0;
        GetWindowThreadProcessId(candidate, &pid);
        if (pid != self->process.dwProcessId) return TRUE;
        wchar_t name[128]{};
        GetClassNameW(candidate, name, 128);
        if (wcscmp(name, L"RustyTreeMainWindow") != 0) return TRUE;
        self->window = candidate;
        return FALSE;
    }
    void wait_for_rows(unsigned count) {
        auto deadline = GetTickCount64() + 15000;
        do {
            require(WaitForSingleObject(process.hProcess, 0) == WAIT_TIMEOUT, "process exited");
            if (!window) EnumWindows(locate, reinterpret_cast<LPARAM>(this));
            if (window && IsWindowVisible(GetDlgItem(window, 12))) {
                DWORD_PTR seen = 0;
                if (SendMessageTimeoutW(GetDlgItem(window, 2), LVM_GETITEMCOUNT, 0, 0,
                                        SMTO_ABORTIFHUNG, 1000, &seen) && seen == count) {
                    return;
                }
            }
            Sleep(15);
        } while (GetTickCount64() < deadline);
        throw std::runtime_error("row count timeout");
    }
    bool close() {
        DWORD owner = 0;
        if (window) GetWindowThreadProcessId(window, &owner);
        if (owner == process.dwProcessId) PostMessageW(window, WM_CLOSE, 0, 0);
        if (WaitForSingleObject(process.hProcess, 3000) != WAIT_OBJECT_0) return false;
        DWORD code{};
        return GetExitCodeProcess(process.hProcess, &code) && code == 0;
    }
    ~TestApp() {
        if (WaitForSingleObject(process.hProcess, 0) == WAIT_TIMEOUT && !close()) {
            // This process created the isolated copy. No other PID is targeted.
            TerminateProcess(process.hProcess, 99);
            WaitForSingleObject(process.hProcess, 1000);
        }
        CloseHandle(process.hProcess);
    }
};

static std::wstring name_of(IUIAutomationElement* element) {
    BSTR text{};
    check(element->get_CurrentName(&text), "name");
    std::wstring result(text ? text : L"", SysStringLen(text));
    SysFreeString(text);
    return result;
}

static CONTROLTYPEID type_of(IUIAutomationElement* element) {
    CONTROLTYPEID type{};
    check(element->get_CurrentControlType(&type), "control type");
    return type;
}

static Element from(IUIAutomation* client, HWND hwnd) {
    Element element;
    check(client->ElementFromHandle(hwnd, &element), "ElementFromHandle");
    require(element.Get() != nullptr, "missing element");
    return element;
}

static void select_item(const Element& element) {
    ComPtr<IUIAutomationSelectionItemPattern> selection;
    check(element->GetCurrentPatternAs(UIA_SelectionItemPatternId, IID_PPV_ARGS(&selection)),
          "selection pattern");
    require(selection.Get() != nullptr, "missing SelectionItemPattern");
    check(selection->Select(), "select");
    BOOL selected = FALSE;
    check(selection->get_CurrentIsSelected(&selected), "is selected");
    require(selected != FALSE, "selection lost");
}

template<typename Visit>
static void each(IUIAutomation* client, IUIAutomationElement* parent, TreeScope scope, Visit visit) {
    ComPtr<IUIAutomationCondition> any;
    ComPtr<IUIAutomationElementArray> objects;
    check(client->CreateTrueCondition(&any), "condition");
    check(parent->FindAll(scope, any.Get(), &objects), "FindAll");
    int total = 0;
    check(objects->get_Length(&total), "array size");
    for (int i = 0; i < total; ++i) {
        Element item;
        check(objects->GetElement(i, &item), "child");
        visit(item, type_of(item.Get()));
    }
}

static void logical_size(IUIAutomation* client, TestApp& app, bool german) {
    auto key = GetDlgItem(app.window, 7);
    auto metric = from(client, key);
    if (name_of(metric.Get()) == (german ? L"Größe" : L"Size")) return;
    SetForegroundWindow(app.window);
    // The popup is modal. Post the click asynchronously, then query only
    // the menu owned by the UI thread of this test instance.
    require(PostMessageW(key, BM_CLICK, 0, 0) != FALSE, "open metric menu");
    HWND popup{};
    const auto deadline = GetTickCount64() + 5000;
    while (!popup && GetTickCount64() < deadline) {
        EnumThreadWindows(app.process.dwThreadId, [](HWND w, LPARAM context) -> BOOL {
            wchar_t name[64]{};
            GetClassNameW(w, name, 64);
            if (wcscmp(name, L"#32768") == 0 && IsWindowVisible(w)) {
                *reinterpret_cast<HWND*>(context) = w;
                return FALSE;
            }
            return TRUE;
        }, reinterpret_cast<LPARAM>(&popup));
        if (!popup) Sleep(15);
    }
    require(popup != nullptr, "metric popup missing");
    const bool foreground = GetForegroundWindow() == app.window;
    auto menu = from(client, popup);
    Element size;
    each(client, menu.Get(), TreeScope_Descendants, [&](const Element& e, CONTROLTYPEID t) {
        if (t == UIA_MenuItemControlTypeId && name_of(e.Get()) == (german ? L"Größe" : L"Size")) size = e;
    });
    require(size.Get() != nullptr, "logical size menu item");
    ComPtr<IUIAutomationInvokePattern> choose;
    check(size->GetCurrentPatternAs(UIA_InvokePatternId, IID_PPV_ARGS(&choose)), "metric invoke");
    require(choose.Get() != nullptr, "missing metric InvokePattern");
    // In a disconnected desktop Windows exposes the native menu but its
    // Invoke provider cannot move global input focus. Address only this
    // instance's menu loop with genuine navigation keys in that case.
    if (foreground) {
        check(choose->Invoke(), "logical size");
    } else {
        std::cout << "Menu | local key messages, no foreground desktop\n";
        for (auto k : { VK_DOWN, VK_RETURN }) {
            require(PostMessageW(app.window, WM_KEYDOWN, k, 1) != FALSE, "menu key");
            require(PostMessageW(app.window, WM_KEYUP, k, 0xc0000001) != FALSE, "menu up");
            Sleep(90);
        }
    }
    while (GetTickCount64() < deadline) {
        if (name_of(metric.Get()) == (german ? L"Größe" : L"Size")) return;
        Sleep(15);
    }
    std::cerr << "Menu | foreground at open " << foreground
              << " | foreground at end " << (GetForegroundWindow() == app.window)
              << " | popup still visible " << IsWindowVisible(popup) << "\n";
    throw std::runtime_error("logical size not applied");
}

static void test(const wchar_t* exe, const wchar_t* data, bool german) {
    std::cout << (german ? "DE" : "EN") << " | ";
    TestApp app(exe, data, german);
    app.wait_for_rows(2);
    ComPtr<IUIAutomation> client;
    check(CoCreateInstance(__uuidof(CUIAutomation8), nullptr, CLSCTX_INPROC_SERVER,
                           IID_PPV_ARGS(&client)), "CUIAutomation8");
    auto root = from(client.Get(), app.window);
    auto button = from(client.Get(), GetDlgItem(app.window, 12));
    auto list = from(client.Get(), GetDlgItem(app.window, 2));
    int buttons = 0, panes = 0, edits = 0;
    each(client.Get(), root.Get(), TreeScope_Children, [&](const Element&, CONTROLTYPEID type) {
        buttons += type == UIA_ButtonControlTypeId;
        panes += type == UIA_PaneControlTypeId;
        edits += type == UIA_EditControlTypeId;
    });
    bool first = false, second = false;
    int items = 0;
    each(client.Get(), list.Get(), TreeScope_Descendants, [&](const Element& e, CONTROLTYPEID t) {
        if (t == UIA_ListItemControlTypeId || t == UIA_DataItemControlTypeId) {
            ++items;
            auto text = name_of(e.Get());
            first |= text.find(L"Bauteile") != std::wstring::npos;
            second |= text.find(L"Entwurf") != std::wstring::npos;
        }
    });
    std::cout << "CUIAutomation8 | buttons " << buttons << " | edits " << edits
              << " | panes " << panes << " | button type " << type_of(button.Get())
              << " | list type " << type_of(list.Get()) << " | items " << items
              << " | expected folder names " << static_cast<int>(first) + static_cast<int>(second)
              << "/2\n" << std::flush;
    require(type_of(button.Get()) == UIA_ButtonControlTypeId && buttons > 0, "button role");
    require(name_of(button.Get()).find(german ? L"Größte Dateien" : L"Largest files") != std::wstring::npos, "button name");
    require(type_of(list.Get()) == UIA_ListControlTypeId ||
            type_of(list.Get()) == UIA_DataGridControlTypeId, "list role");
    require(items == 2 && first && second, "folder names");
    // Both controls are custom drawn. If visible, they must still provide
    // meaningful UIA names. The edit field is intentionally not required.
    if (auto h = GetDlgItem(app.window, 23); h && IsWindowVisible(h)) {
        const auto lens = name_of(from(client.Get(), h).Get());
        require(lens.find(german ? L"Pfadlupe" : L"Path lens") != std::wstring::npos &&
                lens.find(L"Testdaten") != std::wstring::npos &&
                lens.find(german ? L"100 %" : L"100%") != std::wstring::npos, "lens label");
        std::cout << "Lens | focus and total share accessible\n";
    }
    if (auto h = GetDlgItem(app.window, 24); h && IsWindowVisible(h)) {
        const auto path = name_of(from(client.Get(), h).Get());
        require(path.find(L"Testdaten") != std::wstring::npos, "breadcrumb label");
        std::cout << "Path | root accessible\n";
    }
    logical_size(client.Get(), app, german);
    ComPtr<IUIAutomationInvokePattern> invoke;
    check(button->GetCurrentPatternAs(UIA_InvokePatternId, IID_PPV_ARGS(&invoke)), "InvokePattern");
    require(invoke.Get() != nullptr, "missing InvokePattern");
    check(invoke->Invoke(), "open ranking via UIA");
    app.wait_for_rows(4);
    list = from(client.Get(), GetDlgItem(app.window, 2));
    Element largest, other;
    int rank = 0, headers = 0, cells = 0;
    bool size = false, folder = false, metric_header = false;
    each(client.Get(), list.Get(), TreeScope_Descendants, [&](const Element& e, CONTROLTYPEID t) {
        if (t == UIA_ListItemControlTypeId || t == UIA_DataItemControlTypeId) {
            ++rank;
            if (rank == 1 && name_of(e.Get()).find(L"Hauptentwurf.dwg") != std::wstring::npos)
                largest = e;
            if (rank == 2) other = e;
        } else if (t == UIA_HeaderItemControlTypeId) {
            ++headers;
            auto header = name_of(e.Get());
            if (header.find((german ? L"Größe" : L"Size")) != std::wstring::npos &&
                header.find(L"↓") != std::wstring::npos) metric_header = true;
        } else if (t == UIA_TextControlTypeId) {
            ++cells;
            auto name = name_of(e.Get());
            size |= name.find(L"15 KiB") != std::wstring::npos;
            folder |= name.find(L"Entwurf") != std::wstring::npos;
        }
    });
    require(rank == 4 && largest.Get(), "largest file first");
    require(metric_header, "active metric and sorting in accessible header");
    ComPtr<IUIAutomationGridPattern> grid;
    const auto hr = list->GetCurrentPatternAs(UIA_GridPatternId, IID_PPV_ARGS(&grid));
    std::cout << "Ranking | headers " << headers << " | text cells " << cells
              << " | size " << size << " | folder " << folder
              << " | grid " << (SUCCEEDED(hr) && grid.Get()) << "\n";
    if (grid.Get()) {
        int rows = 0, cols = 0;
        check(grid->get_CurrentRowCount(&rows), "row count");
        check(grid->get_CurrentColumnCount(&cols), "column count");
        std::cout << "Grid | rows " << rows << " | columns " << cols << "\n";
        require(rows == 4 && cols >= 3, "missing ranking columns");
        size = folder = false;
        for (int c = 0; c < cols; ++c) {
            Element cell;
            check(grid->GetItem(0, c, &cell), "grid cell");
            auto name = name_of(cell.Get());
            size |= name.find(L"15 KiB") != std::wstring::npos;
            folder |= name.find(L"Entwurf") != std::wstring::npos;
        }
    }
    require(size && folder, "size or location missing");
    require(other.Get() != nullptr, "missing second row");
    select_item(other);
    select_item(largest);
    require(app.close(), "normal application shutdown");
    std::cout << "UIA passed | logical size, ranking button, Invoke, 4 items, 15 KiB first, path, SelectionItem\n";
}

int wmain(int argc, wchar_t** argv) {
    if (argc != 3 || FAILED(CoInitializeEx(nullptr, COINIT_MULTITHREADED))) return 2;
    int result = 0;
    try {
        test(argv[1], argv[2], false);
        test(argv[1], argv[2], true);
    }
    catch (const std::exception& e) {
        std::cerr << "UIA test failed: " << e.what() << '\n';
        result = 1;
    }
    CoUninitialize();
    return result;
}
