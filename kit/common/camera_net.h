// SPDX-License-Identifier: MIT
// camera_net.h: what the camera link (kit/link/camlink.cpp) and the editor's camera helper (kit/probe/camset_probe.cpp)
// share about a network camera: its address and MAC address, as the SDK names it and as this computer's own network
// neighbour table (ARP) holds it; where the files below are (homeDir, camsetDir); the login the credentials file
// ~/.config/camset/network.json keeps for it (the file's shape and the order the login is looked up in: each
// program's header), and the check that the file is private; the fingerprint each camera showed the first time
// (~/.config/camset/known_cameras.json, below), so a login goes only to the camera it was saved for; and the body a
// camera reached by its address is (lanModel). Header-only; both programs are one file.
// kit/common/camera_net_test.cpp checks the parts that need no camera.
//
// The helpers take plain std::strings; only narrow and sdkMacText read the SDK's text (CrChar: wchar_t on Windows,
// where the SDK is built with UNICODE as in Sony's samples, char elsewhere), and they and lanModel are templates, so
// this file needs none of the SDK's headers. Include it before them: on Windows it brings in winsock2.h and
// iphlpapi.h (SendARP), which must come before anything that brings in windows.h.
#pragma once

#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <winsock2.h>
#include <ws2tcpip.h>
#include <iphlpapi.h>   // SendARP, for neighbourMac
#include <windows.h>
#include <aclapi.h>
#include <fcntl.h>
#include <io.h>
#include <process.h>
#include <sddl.h>
#include <share.h>
#include <sys/stat.h>
#ifdef _MSC_VER
#pragma comment(lib, "advapi32.lib")
#endif
#else
#include <arpa/inet.h>
#include <cerrno>
#include <fcntl.h>
#include <netinet/in.h>
#include <poll.h>
#include <sys/socket.h>
#include <unistd.h>
#endif

#include <atomic>
#include <cctype>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iterator>
#include <map>
#include <sstream>
#include <string>
#include <utility>
#include <vector>

// An environment variable's text; empty when it is not set. For the ASCII settings: CAMSET_IP, CAMSET_MAC, CAMSET_MODEL.
inline std::string envText(const char* name) {
    const char* v = std::getenv(name);
    return v ? std::string(v) : std::string();
}

// The text without the blanks at either end.
inline std::string trimmed(const std::string& s) {
    const size_t a = s.find_first_not_of(" \t\r\n"), b = s.find_last_not_of(" \t\r\n");
    return a == std::string::npos ? std::string() : s.substr(a, b - a + 1);
}

// The SDK's text (wchar_t on Windows, char elsewhere) as a narrow string, up to its first NUL and at most `size`
// characters; non-ASCII becomes '?'. For the SDK's ASCII texts: addresses, model names, connection types.
template <class C>
inline std::string narrow(const C* c, size_t size = (size_t)-1) {
    std::string s;
    if (c) for (size_t k = 0; k < size && c[k]; ++k) s += ((unsigned)c[k] < 128) ? (char)c[k] : '?';
    return s;
}

// The MAC address the SDK names for a camera object (an SCRSDK::ICrCameraObjectInfo), as text. It is read no further
// than the size the SDK gives, as Sony's RemoteCli sample reads it (the text need not end in a NUL); a size of 0 reads
// up to the NUL. Sony's API reference: it is the wired or the wireless LAN card's, by model, not by the connection in use.
template <class CameraInfo>
inline std::string sdkMacText(const CameraInfo* o) {
    if (!o) return "";
    const auto size = o->GetMACAddressCharSize();
    return narrow(o->GetMACAddressChar(), size ? (size_t)size : (size_t)-1);
}

// A MAC address as the SDK prints it: upper-case hex pairs joined by ':' ('-' is read as ':'); empty when the text
// is not one, or is all zero (a camera object made without a MAC).
inline std::string macKey(const std::string& m) {
    std::string o;
    for (char c : m) if (!std::isspace((unsigned char)c)) o += c == '-' ? ':' : (char)std::toupper((unsigned char)c);
    if (o.size() != 17 || o == "00:00:00:00:00:00") return "";
    for (size_t k = 0; k < o.size(); ++k)
        if (k % 3 == 2 ? o[k] != ':' : !std::isxdigit((unsigned char)o[k])) return "";
    return o;
}

// The four numbers of a dotted-decimal IPv4 address ("192.168.1.50"); false for any other text.
inline bool ipv4Bytes(const std::string& ip, unsigned b[4]) {
    size_t i = 0;
    for (int part = 0; part < 4; ++part) {
        if (part) { if (i >= ip.size() || ip[i] != '.') return false; ++i; }
        size_t j = i;
        unsigned v = 0;
        while (j < ip.size() && j - i < 3 && std::isdigit((unsigned char)ip[j])) v = v * 10 + (unsigned)(ip[j++] - '0');
        if (j == i || v > 255) return false;
        b[part] = v;
        i = j;
    }
    return i == ip.size();
}

// The address as the SDK's CreateCameraObjectInfoEthernetConnection takes it, from ipv4Bytes: the first number in the
// lowest byte.
inline uint32_t ipv4Value(const unsigned b[4]) {
    return static_cast<uint32_t>(b[0] | b[1] << 8 | b[2] << 16 | b[3] << 24);
}

// Fast non-blocking IPv4 TCP reachability pre-check (`timeoutMs`), avoiding the ~75 s OS SYN stall in SDK
// GetFingerprint() when a previously saved Wi-Fi or LAN address is no longer reachable.
inline bool tcpReachable(const std::string& ip, uint16_t port, int timeoutMs) {
    unsigned b[4];
    if (!ipv4Bytes(ip, b) || port == 0) return false;
    if (timeoutMs < 1) timeoutMs = 1;
#ifdef _WIN32
    WSADATA wsa{};
    if (WSAStartup(MAKEWORD(2, 2), &wsa) != 0) return false;
    struct Cleanup { ~Cleanup() { WSACleanup(); } } cleanup;
    SOCKET fd = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
    if (fd == INVALID_SOCKET) return false;
    u_long nonblock = 1;
    ioctlsocket(fd, FIONBIO, &nonblock);
#else
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) return false;
    const int flags = fcntl(fd, F_GETFL, 0);
    if (flags < 0 || fcntl(fd, F_SETFL, flags | O_NONBLOCK) < 0) {
        close(fd);
        return false;
    }
#endif
    sockaddr_in addr{};
    addr.sin_family = AF_INET;
    addr.sin_port = htons(port);
    addr.sin_addr.s_addr = htonl(static_cast<uint32_t>((b[0] << 24) | (b[1] << 16) | (b[2] << 8) | b[3]));
#ifdef _WIN32
    const int rc = connect(fd, reinterpret_cast<const sockaddr*>(&addr), sizeof addr);
    bool ok = (rc == 0);
    if (!ok && WSAGetLastError() == WSAEWOULDBLOCK) {
        fd_set wfds;
        FD_ZERO(&wfds);
        FD_SET(fd, &wfds);
        timeval tv{timeoutMs / 1000, (timeoutMs % 1000) * 1000};
        if (select(0, nullptr, &wfds, nullptr, &tv) > 0) {
            int soErr = 0;
            int len = sizeof soErr;
            ok = getsockopt(fd, SOL_SOCKET, SO_ERROR, reinterpret_cast<char*>(&soErr), &len) == 0 && soErr == 0;
        }
    }
    closesocket(fd);
    return ok;
#else
    const int rc = connect(fd, reinterpret_cast<const sockaddr*>(&addr), sizeof addr);
    bool ok = (rc == 0);
    if (!ok && errno == EINPROGRESS) {
        pollfd pfd{fd, POLLOUT, 0};
        const auto end = std::chrono::steady_clock::now() + std::chrono::milliseconds(timeoutMs);
        for (;;) {
            const auto rem = std::chrono::duration_cast<std::chrono::milliseconds>(end - std::chrono::steady_clock::now()).count();
            if (rem <= 0) break;
            const int pr = poll(&pfd, 1, static_cast<int>(rem));
            if (pr > 0) {
                int soErr = 0;
                socklen_t len = sizeof soErr;
                ok = getsockopt(fd, SOL_SOCKET, SO_ERROR, &soErr, &len) == 0 && soErr == 0;
                break;
            }
            if (pr == 0 || errno != EINTR) break;
        }
    }
    close(fd);
    return ok;
#endif
}

inline bool cameraPortReachable(const std::string& ip, bool ssh, int timeoutMs) {
    return tcpReachable(ip, ssh ? 22 : 15740, timeoutMs);
}

// The six bytes of a MAC address (any text macKey reads), for the camera object made from the address; false, and six
// zeros, for any other text.
inline bool macBytes(const std::string& mac, unsigned char out[6]) {
    for (int k = 0; k < 6; ++k) out[k] = 0;
    const std::string m = macKey(mac);
    if (m.empty()) return false;
    for (int k = 0; k < 6; ++k) out[k] = static_cast<unsigned char>(std::stoul(m.substr(3 * static_cast<size_t>(k), 2), nullptr, 16));
    return true;
}

// Parse macOS `arp -n <ip>` / `arp -an` output (`? (IP) at MAC on ...`), skipping `(incomplete)`, all-zero,
// and broadcast addresses and checking every matching line so an earlier interface's `(incomplete)` does not hide a
// later MAC address.
inline std::string parseMacArpOutput(const std::string& out, const std::string& ip) {
    const std::string tag = "(" + ip + ") at ";
    std::istringstream ss(out);
    std::string line;
    while (std::getline(ss, line)) {
        const size_t pos = line.find(tag);
        if (pos == std::string::npos) continue;
        std::istringstream tok(line.substr(pos + tag.size()));
        std::string mac;
        if (!(tok >> mac) || mac == "(incomplete)") continue;
        // macOS prints single-digit octets without leading zeros (`0:11:22:33:44:55`).
        unsigned v[6] = {};
        std::istringstream ms(mac);
        std::string part;
        int n = 0;
        bool ok = true;
        while (n < 6 && std::getline(ms, part, ':')) {
            if (part.empty() || part.size() > 2) { ok = false; break; }
            unsigned val = 0;
            for (unsigned char c : part) {
                if (!std::isxdigit(c)) { ok = false; break; }
                val = (val << 4) | (unsigned)(std::isdigit(c) ? c - '0' : std::tolower(c) - 'a' + 10);
            }
            if (!ok || val > 0xFF) { ok = false; break; }
            v[n++] = val;
        }
        if (!ok || n != 6 || ms.peek() != std::char_traits<char>::eof() || (!mac.empty() && mac.back() == ':')) continue;
        char text[18];
        std::snprintf(text, sizeof text, "%02X:%02X:%02X:%02X:%02X:%02X", v[0], v[1], v[2], v[3], v[4], v[5]);
        const std::string k = macKey(text);
        if (!k.empty() && k != "FF:FF:FF:FF:FF:FF") return k;
    }
    return "";
}

// The MAC address this computer's own network neighbour table (ARP) holds for an IPv4 address it has just talked to,
// as macKey prints it; empty when the table holds none or the text is not a dotted-decimal address. It names the
// network card that answered at the address, which can be another card than the one the SDK names (sdkMacText).
inline std::string neighbourMac(const std::string& ip) {
    unsigned b[4];
    if (!ipv4Bytes(ip, b)) return "";
#if defined(_WIN32)
    // SendARP answers from the table, or asks on the network when the table has no entry
    ULONG mac[2] = {0, 0}, len = 6;
    const IPAddr dest = (IPAddr)(b[0] | b[1] << 8 | b[2] << 16 | b[3] << 24);   // network byte order
    if (SendARP(dest, 0, mac, &len) != NO_ERROR || len != 6) return "";
    const unsigned char* m = (const unsigned char*)mac;
    char text[18];
    std::snprintf(text, sizeof text, "%02X:%02X:%02X:%02X:%02X:%02X", m[0], m[1], m[2], m[3], m[4], m[5]);
    const std::string k = macKey(text);
    return k == "FF:FF:FF:FF:FF:FF" ? std::string() : k;
#elif defined(__linux__)
    // /proc/net/arp: a heading line, then one entry per line: IP address, HW type, Flags, HW address, Mask, Device;
    // an entry still being resolved has an all-zero HW address, which macKey turns into ""
    std::ifstream f("/proc/net/arp");
    std::string line;
    std::getline(f, line);
    while (std::getline(f, line)) {
        std::istringstream ss(line);
        std::string addr, type, flags, hw;
        if (ss >> addr >> type >> flags >> hw && addr == ip)
            if (std::string k = macKey(hw); !k.empty() && k != "FF:FF:FF:FF:FF:FF") return k;
    }
    return "";
#elif defined(__APPLE__)
    auto runArp = [](const std::string& cmd) {
        std::string out;
        if (FILE* p = popen(cmd.c_str(), "r")) {
            char buf[256];
            while (std::fgets(buf, sizeof buf, p)) out += buf;
            pclose(p);
        }
        return out;
    };
    if (std::string k = parseMacArpOutput(runArp("/usr/sbin/arp -n " + ip + " 2>/dev/null"), ip); !k.empty()) return k;
    return parseMacArpOutput(runArp("/usr/sbin/arp -an 2>/dev/null"), ip);
#else
    return "";
#endif
}

// ---------- where the files are ----------
// The user's home folder: HOME, else (Windows) USERPROFILE, as the editor looks them up; empty when neither is set.
// Windows: read as UTF-16, since the narrow environment is in the ANSI code page and a user name outside it (or any
// non-ASCII one, read as UTF-8) would name another folder, where no credentials file is.
#ifdef _WIN32
inline std::filesystem::path envPath(const wchar_t* name) {
    const DWORD size = GetEnvironmentVariableW(name, nullptr, 0);
    if (size == 0) return {};
    std::wstring v(size, L'\0');
    const DWORD got = GetEnvironmentVariableW(name, v.data(), size);
    if (got == 0 || got >= size) return {};
    v.resize(got);
    return std::filesystem::path(v);
}
#endif

// Overwrite string contents before releasing so credentials/secrets are not left in freed heap memory.
inline void wipeString(std::string* s) {
    if (!s) return;
    if (!s->empty()) {
        volatile char* p = &(*s)[0];
        for (size_t i = 0; i < s->size(); ++i) p[i] = '\0';
        std::atomic_signal_fence(std::memory_order_seq_cst);
    }
    s->clear();
}

inline void wipeString(std::string& s) {
    wipeString(&s);
}

inline std::filesystem::path homeDir() {
#ifdef _WIN32
    auto pick = [](const wchar_t* name) -> std::filesystem::path {
        const std::filesystem::path p = envPath(name);
        const std::string t = trimmed(p.u8string());
        return t.empty() ? std::filesystem::path() : std::filesystem::u8path(t);
    };
    std::filesystem::path h = pick(L"USERPROFILE");
    if (h.empty()) h = pick(L"HOME");
#else
    const char* raw = std::getenv("HOME");
    const std::string t = raw ? trimmed(std::string(raw)) : std::string();
    std::filesystem::path h = t.empty() ? std::filesystem::path() : std::filesystem::u8path(t);
#endif
    if (h.empty() || !h.is_absolute()) return {};
    return h;
}

// The folder that keeps the credentials file (network.json) and the cameras this computer trusts
// (known_cameras.json): ~/.config/camset; empty without a home folder.
inline std::filesystem::path camsetDir() {
    const std::filesystem::path home = homeDir();
    return home.empty() ? home : home / ".config" / "camset";
}

// ---------- the credentials file ----------
// A small reader for its shape: every string, keyed by its path of keys joined by '\n' ("user",
// "cameras\nAA:BB:CC:DD:EE:FF\nuser"); numbers, booleans and arrays are skipped. It stops at the first malformed part.
namespace creds {
inline void ws(const std::string& s, size_t& i) { while (i < s.size() && std::isspace((unsigned char)s[i])) ++i; }

inline bool hex4(const std::string& s, size_t at, unsigned* v) {
    if (at + 4 > s.size()) return false;
    *v = 0;
    for (size_t k = at; k < at + 4; ++k) {
        char c = s[k];
        *v <<= 4;
        if (c >= '0' && c <= '9') *v |= (unsigned)(c - '0');
        else if (c >= 'a' && c <= 'f') *v |= (unsigned)(c - 'a' + 10);
        else if (c >= 'A' && c <= 'F') *v |= (unsigned)(c - 'A' + 10);
        else return false;
    }
    return true;
}

inline void utf8(std::string& o, unsigned c) {
    if (c < 0x80) o += (char)c;
    else if (c < 0x800) { o += (char)(0xC0 | c >> 6); o += (char)(0x80 | (c & 0x3F)); }
    else if (c < 0x10000) { o += (char)(0xE0 | c >> 12); o += (char)(0x80 | (c >> 6 & 0x3F)); o += (char)(0x80 | (c & 0x3F)); }
    else { o += (char)(0xF0 | c >> 18); o += (char)(0x80 | (c >> 12 & 0x3F)); o += (char)(0x80 | (c >> 6 & 0x3F)); o += (char)(0x80 | (c & 0x3F)); }
}

// The JSON string at s[i], escapes decoded; i moves past it.
inline bool str(const std::string& s, size_t& i, std::string& o) {
    if (i >= s.size() || s[i] != '"') return false;
    while (++i < s.size()) {
        char c = s[i];
        if (c == '"') { ++i; return true; }
        if (c != '\\') { o += c; continue; }
        if (++i >= s.size()) return false;
        switch (s[i]) {
            case 'n': o += '\n'; break;
            case 't': o += '\t'; break;
            case 'r': o += '\r'; break;
            case 'b': o += '\b'; break;
            case 'f': o += '\f'; break;
            case 'u': {
                unsigned hi = 0, lo = 0;
                if (!hex4(s, i + 1, &hi)) return false;
                i += 4;
                if (hi >= 0xD800 && hi < 0xE000) {
                    if (hi >= 0xDC00 || i + 2 >= s.size() || s[i + 1] != '\\' || s[i + 2] != 'u' ||
                        !hex4(s, i + 3, &lo) || lo < 0xDC00 || lo >= 0xE000) {
                        return false;
                    }
                    hi = 0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
                    i += 6;
                }
                utf8(o, hi);
                break;
            }
            default: o += s[i];   // \" \\ \/
        }
    }
    return false;
}

// The JSON value at s[i]: its strings go into out under their path; i moves past it.
inline bool value(const std::string& s, size_t& i, const std::string& path, std::map<std::string, std::string>& out, int depth = 0) {
    ws(s, i);
    if (i >= s.size() || depth > 16) return false;
    const char open = s[i];
    if (open == '"') { std::string v; if (!str(s, i, v)) return false; out[path] = v; return true; }
    if (open == '{' || open == '[') {
        const char close = open == '{' ? '}' : ']';
        ++i; ws(s, i);
        if (i < s.size() && s[i] == close) { ++i; return true; }
        for (;;) {
            std::string sub = path + "\n[]";   // an array's strings are kept apart from any key
            if (open == '{') {
                std::string k;
                ws(s, i);
                if (!str(s, i, k)) return false;
                ws(s, i);
                if (i >= s.size() || s[i] != ':') return false;
                ++i;
                sub = path.empty() ? k : path + "\n" + k;
            }
            if (!value(s, i, sub, out, depth + 1)) return false;
            ws(s, i);
            if (i < s.size() && s[i] == ',') { ++i; continue; }
            if (i < s.size() && s[i] == close) { ++i; return true; }
            return false;
        }
    }
    while (i < s.size() && !std::strchr(",}] \t\r\n", s[i])) ++i;   // a number, true, false or null
    return true;
}
}   // namespace creds

// from: "camera" (its own entry), "default", or "" (none). under: for "camera", the MAC address it was found under
// (chooseLogin): "sdk_mac", "neighbour_mac" or "CAMSET_MAC".
struct Login {
    std::string user, password, from, under;
    Login() = default;
    Login(std::string u, std::string pw, std::string f, std::string un)
        : user(std::move(u)), password(std::move(pw)), from(std::move(f)), under(std::move(un)) {}
    Login(const Login&) = default;
    Login& operator=(const Login&) = default;
    Login(Login&&) = default;
    Login& operator=(Login&&) = default;
    ~Login() {
        wipeString(user);
        wipeString(password);
    }
};

// The login for the camera with this MAC address: its own entry under "cameras", else the default pair.
inline Login pickLogin(const std::string& text, const std::string& mac) {
    std::map<std::string, std::string> f;
    struct MapWiper {
        std::map<std::string, std::string>& m;
        ~MapWiper() {
            for (auto& kv : m) wipeString(kv.second);
        }
    } wipeGuard{f};
    size_t i = 0;
    if (!creds::value(text, i, "", f)) return {};
    if (const std::string want = macKey(mac); !want.empty())
        for (auto& [k, v] : f) {
            auto a = k.find('\n'), b = k.rfind('\n');   // "cameras\n<MAC>\nuser"
            if (a == std::string::npos || a == b || k.compare(0, a, "cameras") != 0 || k.substr(b + 1) != "user" || v.empty()) continue;
            std::string key = k.substr(a + 1, b - a - 1);
            if (macKey(key) != want) continue;
            auto p = f.find("cameras\n" + key + "\npassword");
            return {v, p == f.end() ? "" : p->second, "camera", ""};
        }
    if (!f["user"].empty()) return {f["user"], f["password"], "default", ""};
    return {};
}

// The login for a network camera: its own entry under the first of these MAC addresses that has one, the one the SDK
// names for the camera it found at the address (sdkMac), the one this computer's neighbour table holds for the
// address (seenMac), CAMSET_MAC (envMac); else the default pair, else none. One camera can carry two MAC addresses,
// since the SDK names its wired or its wireless card by model, while the neighbour table holds the card that answered.
inline Login chooseLogin(const std::string& text, const std::string& sdkMac, const std::string& seenMac, const std::string& envMac) {
    const std::pair<const std::string*, const char*> tries[] = {
        {&sdkMac, "sdk_mac"}, {&seenMac, "neighbour_mac"}, {&envMac, "CAMSET_MAC"}};
    for (const auto& [mac, under] : tries)
        if (!mac->empty())
            if (Login l = pickLogin(text, *mac); l.from == "camera") { l.under = under; return l; }
    return pickLogin(text, "");   // the default pair, when there is one
}

// ---------- the credentials file must be private ----------
// True when other users of this computer may read or change the file (any group or others permission bit on POSIX, or
// an explicit broad DACL entry on Windows for Everyone, Users, Authenticated Users, or Guests). False when there is no file.
inline bool openToOthers(const std::filesystem::path& p) {
#ifdef _WIN32
    namespace fs = std::filesystem;
    std::error_code ec;
    if (!fs::exists(p, ec) || ec) return false;
    PACL dacl = nullptr;
    PSECURITY_DESCRIPTOR sd = nullptr;
    const DWORD rc = GetNamedSecurityInfoW(
        p.c_str(), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION,
        nullptr, nullptr, &dacl, nullptr, &sd);
    if (rc != ERROR_SUCCESS) {
        if (sd) LocalFree(sd);
        return false;
    }
    auto isBroadSid = [](WELL_KNOWN_SID_TYPE kind, PSID sid) -> bool {
        BYTE buf[SECURITY_MAX_SID_SIZE];
        DWORD sz = sizeof(buf);
        return CreateWellKnownSid(kind, nullptr, buf, &sz) && EqualSid(sid, buf);
    };
    bool open = false;
    if (dacl) {
        ACL_SIZE_INFORMATION info{};
        if (GetAclInformation(dacl, &info, sizeof(info), AclSizeInformation)) {
            for (DWORD i = 0; i < info.AceCount && !open; ++i) {
                LPVOID rawAce = nullptr;
                if (!GetAce(dacl, i, &rawAce) || !rawAce) continue;
                auto* hdr = static_cast<PACE_HEADER>(rawAce);
                if (hdr->AceType != ACCESS_ALLOWED_ACE_TYPE) continue;
                if (hdr->AceFlags & INHERIT_ONLY_ACE) continue;
                auto* ace = static_cast<PACCESS_ALLOWED_ACE>(rawAce);
                if (ace->Mask == 0) continue;
                PSID sid = reinterpret_cast<PSID>(&ace->SidStart);
                if (isBroadSid(WinWorldSid, sid) || isBroadSid(WinBuiltinUsersSid, sid) ||
                    isBroadSid(WinAuthenticatedUserSid, sid) || isBroadSid(WinBuiltinGuestsSid, sid)) {
                    open = true;
                }
            }
        }
    }
    if (sd) LocalFree(sd);
    return open;
#else
    namespace fs = std::filesystem;
    std::error_code ec;
    const fs::file_status st = fs::status(p, ec);
    if (ec || !fs::exists(st) || st.permissions() == fs::perms::unknown) return false;
    return (st.permissions() & (fs::perms::group_all | fs::perms::others_all)) != fs::perms::none;
#endif
}

// What to say about a credentials file others can read: why it was not used, and how to make it private.
inline std::string openToOthersText(const std::filesystem::path& p) {
    const std::string f = p.u8string();
    return "The file that keeps the camera's user name and password (" + f + ") can be read by other users of this "
           "computer, so it was not used. Make it private (chmod 600 '" + f + "', or save the login again in the "
           "editor), then try again.";
}

// A file's whole text; empty when there is none.
inline std::string fileText(const std::filesystem::path& p) {
    std::ifstream f(p, std::ios::binary);
    return std::string((std::istreambuf_iterator<char>(f)), std::istreambuf_iterator<char>());
}

// The credentials file in `dir` (camsetDir): its text, or `open` when other users of this computer may read it, which
// is then not read (openToOthers). No folder or no file: an empty text.
struct Credentials {
    std::filesystem::path file;
    std::string text;
    bool open = false;
    Credentials() = default;
    Credentials(const Credentials&) = default;
    Credentials& operator=(const Credentials&) = default;
    Credentials(Credentials&&) = default;
    Credentials& operator=(Credentials&&) = default;
    ~Credentials() { wipeString(text); }
};

inline Credentials readCredentials(const std::filesystem::path& dir) {
    Credentials c;
    if (dir.empty()) return c;
    c.file = dir / "network.json";
    c.open = openToOthers(c.file);
    if (!c.open) c.text = fileText(c.file);
    return c;
}

// ---------- the cameras this computer trusts: ~/.config/camset/known_cameras.json ----------
// The fingerprint each network camera showed when a helper first connected to it (the camera's SSH host key, read with
// GetFingerprint before the user name and password are sent), so a login only ever goes to the camera it was saved
// for. The helpers write it after a successful connection, mode 600, whole (a temporary file renamed over it):
//   {"by_mac": {"00:11:22:33:44:55": "<fingerprint>"}, "by_address": {"192.168.1.50": "<fingerprint>"}}
// A camera is kept under the MAC addresses the SDK and this computer's neighbour table named for it, and under its
// address. Before a login is sent, the fingerprint the camera at the address shows now is compared (checkTrust) with the
// ones kept under any MAC address it carries (the SDK's, the neighbour table's, CAMSET_MAC), or, when none of those has
// one, with the one kept under the address. When it differs, the connection is refused (cause camera_changed) and
// nothing is sent; a camera met for the first time is trusted and kept. The editor's Forget (Connect to the camera,
// Known cameras) removes a camera's entries, so after a reset of the camera's network settings, which gives it a new
// fingerprint, it is trusted again on the next connection; without the editor, remove its lines from the file.

struct Trusted { std::map<std::string, std::string> byMac, byAddress; };

// Parse trusted camera entries from JSON object `text`; empty/whitespace yields an empty Trusted and returns true,
// while invalid JSON, non-object JSON, or trailing tokens return false (fail closed). MACs are normalized via macKey.
inline bool parseTrusted(const std::string& text, Trusted* out) {
    *out = {};
    size_t i = 0;
    creds::ws(text, i);
    if (i == text.size()) return true;
    if (text[i] != '{') return false;
    std::map<std::string, std::string> f;
    if (!creds::value(text, i, "", f)) return false;
    creds::ws(text, i);
    if (i != text.size()) return false;
    for (auto& [k, v] : f) {
        const size_t a = k.find('\n');
        if (a == std::string::npos || k.find('\n', a + 1) != std::string::npos || v.empty()) continue;
        const std::string group = k.substr(0, a), key = k.substr(a + 1);
        if (group == "by_mac") { if (std::string m = macKey(key); !m.empty()) out->byMac[m] = v; }
        else if (group == "by_address" && !key.empty()) out->byAddress[key] = v;
    }
    return true;
}

// Legacy convenience wrapper; use loadTrustedFile/parseTrusted where corrupt files must fail closed.
inline Trusted readTrusted(const std::string& text) {
    Trusted t;
    return parseTrusted(text, &t) ? t : Trusted{};
}

// Read and validate `known_cameras.json`; returns true with empty `*out` only when the file does not exist (ENOENT).
// Fails closed (false) if stat/open/read fails or an existing file is empty or invalid JSON.
inline bool loadTrustedFile(const std::filesystem::path& file, Trusted* out, std::string* err = nullptr) {
    *out = {};
    std::error_code ec;
    if (!std::filesystem::exists(file, ec)) {
        if (ec) {
            if (err) *err = ec.message();
            return false;
        }
        return true;
    }
    std::ifstream f(file, std::ios::binary);
    if (!f.is_open()) {
        if (err) *err = "could not open file";
        return false;
    }
    std::string text((std::istreambuf_iterator<char>(f)), std::istreambuf_iterator<char>());
    if (f.bad()) {
        if (err) *err = "could not read file";
        return false;
    }
    if (trimmed(text).empty() || !parseTrusted(text, out)) {
        *out = {};
        if (err) *err = "invalid JSON in known_cameras.json";
        return false;
    }
    return true;
}

inline std::string trustedUnreadableText(const std::filesystem::path& file) {
    return "The file that keeps the cameras this computer trusts (" + file.u8string() + ") could not be read or parsed "
           "as valid JSON, so the user name and password were not sent and the file was left untouched.";
}

// A JSON string literal.
inline std::string jsonText(const std::string& s) {
    std::string o = "\"";
    for (unsigned char c : s) {
        if (c == '"' || c == '\\') { o += '\\'; o += (char)c; }
        else if (c == '\n') o += "\\n";
        else if (c < 0x20) { char b[8]; std::snprintf(b, sizeof b, "\\u%04x", c); o += b; }
        else o += (char)c;
    }
    return o + "\"";
}

// The file's text for these entries.
inline std::string trustedText(const Trusted& t) {
    auto block = [](const std::map<std::string, std::string>& m) {
        std::string o = "{";
        for (auto& [k, v] : m) o += (o.size() > 1 ? ",\n    " : "\n    ") + jsonText(k) + ": " + jsonText(v);
        return o + (m.empty() ? "}" : "\n  }");
    };
    return "{\n  \"by_mac\": " + block(t.byMac) + ",\n  \"by_address\": " + block(t.byAddress) + "\n}\n";
}

// The fingerprint GetFingerprint wrote (at most len bytes, up to a NUL), without trailing blanks: the text kept and
// compared. Connect is handed the bytes as the SDK wrote them.
inline std::string fingerprintText(const char* fp, size_t len) {
    std::string s;
    for (size_t k = 0; fp && k < len && fp[k]; ++k) s += fp[k];
    while (!s.empty() && std::isspace((unsigned char)s.back())) s.pop_back();
    return s;
}

// What the kept fingerprints say of the camera at `address` that shows `fp` now: "new" (none is kept for it), "same",
// or "changed" (a kept one differs; `differ` names those entries: MAC addresses, or the address). `macs` are the MAC
// addresses the camera carries now (empty ones are skipped); the address's entry counts only when none of them has one.
struct TrustCheck { std::string verdict; std::vector<std::string> differ; };

inline TrustCheck checkTrust(const Trusted& t, const std::string& fp, const std::vector<std::string>& macs, const std::string& address) {
    TrustCheck r{"new", {}};
    bool kept = false;
    for (const std::string& m : macs) {
        const std::string k = macKey(m);
        const auto it = k.empty() ? t.byMac.end() : t.byMac.find(k);
        if (it == t.byMac.end()) continue;
        kept = true;
        bool listed = false;
        for (const std::string& d : r.differ) listed = listed || d == k;
        if ((it->second != fp || fp.empty()) && !listed) r.differ.push_back(k);
    }
    if (!kept) {
        if (const auto it = t.byAddress.find(address); it != t.byAddress.end()) {
            kept = true;
            if (it->second != fp || fp.empty()) r.differ.push_back(address);
        }
    }
    r.verdict = !r.differ.empty() ? "changed" : kept ? "same" : "new";
    return r;
}

// Keep `fp` for the camera just connected to: under each of its MAC addresses and under its address. Another address
// that held the same fingerprint is dropped (the camera moved: that address no longer names it). Nothing is kept for
// an empty fingerprint.
inline void trustCamera(Trusted& t, const std::string& fp, const std::vector<std::string>& macs, const std::string& address) {
    if (fp.empty()) return;
    for (const std::string& m : macs)
        if (std::string k = macKey(m); !k.empty()) t.byMac[k] = fp;
    for (auto it = t.byAddress.begin(); it != t.byAddress.end();) it = it->second == fp ? t.byAddress.erase(it) : std::next(it);
    if (!address.empty()) t.byAddress[address] = fp;
}

// Write a file whole, readable by this user only (mode 600 / owner-only DACL before anything is written into it),
// through a unique temporary file beside it that is renamed over it, so a crash never leaves half a file. A missing
// folder is made, mode 700.
inline bool writePrivateFile(const std::filesystem::path& p, const std::string& text) {
    namespace fs = std::filesystem;
    std::error_code ec;
    const fs::path dir = p.parent_path();
    if (!dir.empty() && !fs::exists(dir, ec)) {
        fs::create_directories(dir, ec);
        fs::permissions(dir, fs::perms::owner_all, fs::perm_options::replace, ec);
    }
    static std::atomic<unsigned long> seq{0};
    const unsigned long n = ++seq;
#ifdef _WIN32
    const long pid = static_cast<long>(_getpid());
#else
    const long pid = static_cast<long>(::getpid());
#endif
    const fs::path tmp =
        dir / fs::u8path("." + p.filename().u8string() + ".part." + std::to_string(pid) + "." + std::to_string(n));
#ifdef _WIN32
    HANDLE h = INVALID_HANDLE_VALUE;
    {
        HANDLE tok = nullptr;
        if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &tok)) return false;
        DWORD need = 0;
        GetTokenInformation(tok, TokenUser, nullptr, 0, &need);
        std::vector<BYTE> tokBuf(need > 0 ? need : 1);
        if (need == 0 || !GetTokenInformation(tok, TokenUser, tokBuf.data(), need, &need)) {
            CloseHandle(tok);
            return false;
        }
        CloseHandle(tok);

        BYTE sysSid[SECURITY_MAX_SID_SIZE], adminSid[SECURITY_MAX_SID_SIZE];
        DWORD sysSz = sizeof(sysSid), adminSz = sizeof(adminSid);
        EXPLICIT_ACCESSW ea[3]{};
        auto* tu = reinterpret_cast<PTOKEN_USER>(tokBuf.data());
        auto setEa = [](EXPLICIT_ACCESSW& out, PSID sid) {
            out.grfAccessPermissions = GENERIC_ALL;
            out.grfAccessMode = SET_ACCESS;
            out.grfInheritance = NO_INHERITANCE;
            out.Trustee.TrusteeForm = TRUSTEE_IS_SID;
            out.Trustee.TrusteeType = TRUSTEE_IS_UNKNOWN;
            out.Trustee.ptstrName = reinterpret_cast<LPWSTR>(sid);
        };
        setEa(ea[0], tu->User.Sid);
        DWORD cnt = 1;
        if (CreateWellKnownSid(WinLocalSystemSid, nullptr, sysSid, &sysSz)) setEa(ea[cnt++], sysSid);
        if (CreateWellKnownSid(WinBuiltinAdministratorsSid, nullptr, adminSid, &adminSz)) setEa(ea[cnt++], adminSid);

        PACL newDacl = nullptr;
        if (SetEntriesInAclW(cnt, ea, nullptr, &newDacl) != ERROR_SUCCESS || !newDacl) {
            return false;
        }
        SECURITY_DESCRIPTOR sd{};
        SECURITY_ATTRIBUTES sa{};
        sa.nLength = sizeof(sa);
        sa.lpSecurityDescriptor = &sd;
        sa.bInheritHandle = FALSE;
        if (InitializeSecurityDescriptor(&sd, SECURITY_DESCRIPTOR_REVISION) &&
            SetSecurityDescriptorDacl(&sd, TRUE, newDacl, FALSE)) {
            h = CreateFileW(tmp.c_str(), GENERIC_WRITE | WRITE_DAC, 0, &sa, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, nullptr);
            if (h != INVALID_HANDLE_VALUE) {
                if (SetSecurityInfo(h, SE_FILE_OBJECT,
                                    DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                                    nullptr, nullptr, newDacl, nullptr) != ERROR_SUCCESS) {
                    CloseHandle(h);
                    h = INVALID_HANDLE_VALUE;
                    std::error_code ignored;
                    fs::remove(tmp, ignored);
                }
            }
        }
        LocalFree(newDacl);
    }
    if (h == INVALID_HANDLE_VALUE) return false;
    bool ok = true;
    size_t off = 0;
    while (off < text.size()) {
        const DWORD chunk = static_cast<DWORD>((std::min)(text.size() - off, static_cast<size_t>(1u << 20)));
        DWORD written = 0;
        if (!WriteFile(h, text.data() + off, chunk, &written, nullptr) || written == 0) {
            ok = false;
            break;
        }
        off += static_cast<size_t>(written);
    }
    if (!CloseHandle(h)) ok = false;
    if (ok) {
        bool moved = false;
        for (int attempt = 0; attempt < 5; ++attempt) {
            if (MoveFileExW(tmp.c_str(), p.c_str(), MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)) {
                moved = true;
                break;
            }
            const DWORD err = GetLastError();
            if (err != ERROR_SHARING_VIOLATION && err != ERROR_ACCESS_DENIED) break;
            Sleep(15);
        }
        ok = moved;
    }
    if (!ok) {
        std::error_code ignored;
        fs::remove(tmp, ignored);
        return false;
    }
    return true;
#else
    const int fd = ::open(tmp.c_str(), O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, 0600);
    if (fd < 0) return false;
    bool ok = true;
    size_t off = 0;
    while (off < text.size()) {
        const ssize_t w = ::write(fd, text.data() + off, text.size() - off);
        if (w <= 0) {
            if (w < 0 && errno == EINTR) continue;
            ok = false;
            break;
        }
        off += static_cast<size_t>(w);
    }
    if (::close(fd) != 0) ok = false;
    if (ok) fs::rename(tmp, p, ec);
    if (!ok || ec) {
        std::error_code ignored;
        fs::remove(tmp, ignored);
        return false;
    }
    return true;
#endif
}

// Keep `fp` for the camera just connected to (trustCamera) in `file`, written whole and private; false when it could
// not be loaded or written (never overwrites a corrupt or unreadable trust file).
inline bool keepTrusted(const std::filesystem::path& file, const std::string& fp, const std::vector<std::string>& macs,
                        const std::string& address) {
    Trusted kept;
    if (!loadTrustedFile(file, &kept)) return false;
    trustCamera(kept, fp, macs, address);
    return writePrivateFile(file, trustedText(kept));
}

// What both helpers say when the camera at `address` shows another fingerprint than the one kept for it in `file`.
inline std::string cameraChangedText(const std::string& address, const std::filesystem::path& file) {
    return "The camera at " + address + " is not the one this computer trusted before (its fingerprint differs), so its "
           "user name and password were not sent. If you reset the camera's network settings, forget it in the editor "
           "(Connect to the camera, Known cameras) or remove its lines from " + file.u8string() + ", then connect again.";
}

// ---------- the body a camera reached by its address is ----------
// When the SDK's search does not list a network camera (Ethernet or Wi-Fi), the helpers make its camera object from
// the address (CreateCameraObjectInfoEthernetConnection), which takes the body's model: from CAMSET_MODEL (the editor
// sets it from the known camera's model; the camera link also takes --model), by the name the camera gives its model.
// Covers all network-capable (Ethernet or Wi-Fi) models supported by Sony SDK 2.02.00 (`CrDefines.h`). A template, so
// this file needs none of the SDK's headers: call lanModel<SCRSDK::CrCameraDeviceModelList>(name, &model) after
// including them. True for a name in the list; for a missing or unknown one, false and the list's first body, which
// the caller says in a note (lanModelNote): the SDK's list has no value for an unknown body.
template <class Model>
inline bool lanModel(const std::string& name, Model* model) {
    const std::pair<const char*, Model> bodies[] = {
        {"ILCE-1M2", Model::CrCameraDeviceModel_ILCE_1M2},
        {"ILCE-1", Model::CrCameraDeviceModel_ILCE_1},
        {"ILCE-9M3", Model::CrCameraDeviceModel_ILCE_9M3},
        {"ILCE-9M2", Model::CrCameraDeviceModel_ILCE_9M2},
        {"ILCE-7RM6", Model::CrCameraDeviceModel_ILCE_7RM6},
        {"ILCE-7RM5", Model::CrCameraDeviceModel_ILCE_7RM5},
        {"ILCE-7CR", Model::CrCameraDeviceModel_ILCE_7CR},
        {"ILCE-7SM3", Model::CrCameraDeviceModel_ILCE_7SM3},
        {"ILCE-7M5", Model::CrCameraDeviceModel_ILCE_7M5},
        {"ILCE-7M4", Model::CrCameraDeviceModel_ILCE_7M4},
        {"ILCE-7CM2", Model::CrCameraDeviceModel_ILCE_7CM2},
        {"ILCE-6700", Model::CrCameraDeviceModel_ILCE_6700},
        {"ILME-FX3", Model::CrCameraDeviceModel_ILME_FX3},
        {"ILME-FX3A", Model::CrCameraDeviceModel_ILME_FX3A},
        {"ILME-FX30", Model::CrCameraDeviceModel_ILME_FX30},
        {"ILME-FX6", Model::CrCameraDeviceModel_ILME_FX6},
        {"ILME-FX2", Model::CrCameraDeviceModel_ILME_FX2},
        {"ILME-FR7", Model::CrCameraDeviceModel_ILME_FR7},
        {"ILX-LR1", Model::CrCameraDeviceModel_ILX_LR1},
        {"MPC-2610", Model::CrCameraDeviceModel_MPC_2610},
        {"BRC-AM7", Model::CrCameraDeviceModel_BRC_AM7},
        {"PXW-Z300", Model::CrCameraDeviceModel_PXW_Z300},
        {"PXW-Z380", Model::CrCameraDeviceModel_PXW_Z380},
        {"PXW-Z200", Model::CrCameraDeviceModel_PXW_Z200},
        {"HXR-NX800", Model::CrCameraDeviceModel_HXR_NX800},
        {"ZV-E1", Model::CrCameraDeviceModel_ZV_E1},
        {"ZV-E10M2", Model::CrCameraDeviceModel_ZV_E10M2},
        {"DSC-RX1RM3", Model::CrCameraDeviceModel_DSC_RX1RM3},
    };
    for (const auto& [n, m] : bodies)
        if (name == n) { *model = m; return true; }
    *model = bodies[0].second;
    return false;
}

// The note for a missing or unknown model: the search did not find the camera, its model is not known, and the
// helper asks as for the list's first body.
inline std::string lanModelNote(const std::string& name, const std::string& address) {
    return (name.empty() ? "the search did not find the camera at " + address + " and its model is unknown (no CAMSET_MODEL)"
                         : "the search did not find the camera at " + address + " and its model, " + name +
                               ", is not one the helpers can reach by its address")
           + "; asking as for an ILCE-1M2, which another body may not answer";
}
