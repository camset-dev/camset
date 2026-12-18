// ftp_server_json.h: strict JSON line parser and range validator for live Sony FTP server profiles sent on stdin
// to camset_probe uploadftp --servers. Kept free of Sony SDK and platform-socket headers so guards_test.cpp compiles
// and verifies it offline on every OS alongside camset_probe.
#pragma once

#include <atomic>
#include <cctype>
#include <cstdint>
#include <istream>
#include <set>
#include <string>
#include <vector>

namespace ftp_server_json {

constexpr uint8_t kServiceTypeFtp = 1;
constexpr size_t kMaxFtpServers = 9;

inline void wipeStr(std::string* s) {
    if (!s) return;
    if (!s->empty()) {
        volatile char* p = &(*s)[0];
        for (size_t i = 0; i < s->size(); ++i) p[i] = '\0';
        std::atomic_signal_fence(std::memory_order_seq_cst);
    }
    s->clear();
}

struct FtpServerItem {
    uint16_t serverId = 0;
    uint8_t serviceType = kServiceTypeFtp;
    std::string displayName;
    std::string hostName;
    uint16_t portNumber = 21;
    std::string userName;
    uint8_t passwordExists = 0;
    std::string password;
    uint8_t passiveMode = 2;  // CrFTPServerPassiveMode_On
    std::string destinationDir;
    uint8_t secureProtocol = 1;  // CrFTPServerUsingSecureProtocol_Off
    uint8_t directoryHierarchy = 1;  // CrFTPServerDirectoryHierarchyType_Standard
    uint8_t overwrite = 1;  // CrFTPServerSameNameFileOverwriteType_Overwrite
    uint8_t rootCertError = 2;  // CrFTPServerRootCertificateErrorSetting_NotConnect

    void wipe() {
        wipeStr(&userName);
        wipeStr(&password);
    }
    FtpServerItem() = default;
    FtpServerItem(const FtpServerItem&) = default;
    FtpServerItem& operator=(const FtpServerItem&) = default;
    FtpServerItem(FtpServerItem&&) = default;
    FtpServerItem& operator=(FtpServerItem&&) = default;
    ~FtpServerItem() { wipe(); }
};

namespace detail {

inline void ws(const std::string& s, size_t& i) {
    while (i < s.size() && (s[i] == ' ' || s[i] == '\t' || s[i] == '\r' || s[i] == '\n')) ++i;
}

inline int hexVal(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

inline bool readJsonStr(const std::string& s, size_t& i, std::string* out) {
    out->clear();
    ws(s, i);
    if (i >= s.size() || s[i] != '"') return false;
    ++i;
    while (i < s.size() && s[i] != '"') {
        unsigned char uc = static_cast<unsigned char>(s[i]);
        if (uc < 0x20) return false;
        if (s[i] != '\\') {
            out->push_back(s[i++]);
            continue;
        }
        ++i;
        if (i >= s.size()) return false;
        const char esc = s[i++];
        switch (esc) {
        case '"':
        case '\\':
        case '/':
            out->push_back(esc);
            break;
        case 'b': out->push_back('\b'); break;
        case 'f': out->push_back('\f'); break;
        case 'n': out->push_back('\n'); break;
        case 'r': out->push_back('\r'); break;
        case 't': out->push_back('\t'); break;
        case 'u': {
            if (i + 4 > s.size()) return false;
            uint32_t cp = 0;
            for (int k = 0; k < 4; ++k) {
                int h = hexVal(s[i + k]);
                if (h < 0) return false;
                cp = (cp << 4) | static_cast<uint32_t>(h);
            }
            i += 4;
            if (cp == 0) return false;
            if (cp >= 0xD800 && cp <= 0xDBFF) {
                if (i + 6 > s.size() || s[i] != '\\' || s[i + 1] != 'u') return false;
                uint32_t low = 0;
                for (int k = 0; k < 4; ++k) {
                    int h = hexVal(s[i + 2 + k]);
                    if (h < 0) return false;
                    low = (low << 4) | static_cast<uint32_t>(h);
                }
                if (low < 0xDC00 || low > 0xDFFF) return false;
                i += 6;
                cp = 0x10000 + (((cp - 0xD800) << 10) | (low - 0xDC00));
            } else if (cp >= 0xDC00 && cp <= 0xDFFF) {
                return false;
            }
            if (cp < 0x80) {
                out->push_back(static_cast<char>(cp));
            } else if (cp < 0x800) {
                out->push_back(static_cast<char>(0xC0 | (cp >> 6)));
                out->push_back(static_cast<char>(0x80 | (cp & 0x3F)));
            } else if (cp < 0x10000) {
                out->push_back(static_cast<char>(0xE0 | (cp >> 12)));
                out->push_back(static_cast<char>(0x80 | ((cp >> 6) & 0x3F)));
                out->push_back(static_cast<char>(0x80 | (cp & 0x3F)));
            } else {
                out->push_back(static_cast<char>(0xF0 | (cp >> 18)));
                out->push_back(static_cast<char>(0x80 | ((cp >> 12) & 0x3F)));
                out->push_back(static_cast<char>(0x80 | ((cp >> 6) & 0x3F)));
                out->push_back(static_cast<char>(0x80 | (cp & 0x3F)));
            }
            break;
        }
        default:
            return false;
        }
    }
    if (i >= s.size() || s[i] != '"') return false;
    ++i;
    return true;
}

inline bool parseUintField(const std::string& s, size_t& i, uint64_t* out) {
    ws(s, i);
    if (i >= s.size() || !std::isdigit(static_cast<unsigned char>(s[i]))) return false;
    uint64_t v = 0;
    while (i < s.size() && std::isdigit(static_cast<unsigned char>(s[i]))) {
        const uint64_t d = static_cast<uint64_t>(s[i] - '0');
        if (v > (UINT64_MAX - d) / 10) return false;
        v = v * 10 + d;
        ++i;
    }
    if (i < s.size() && (s[i] == '.' || s[i] == 'e' || s[i] == 'E')) return false;
    *out = v;
    return true;
}

}  // namespace detail

inline bool parseFtpServerLine(const std::string& line, FtpServerItem* out, std::string* why) {
    *out = FtpServerItem{};
    auto fail = [&](const char* msg) {
        out->wipe();
        *why = msg;
        return false;
    };
    size_t i = 0;
    detail::ws(line, i);
    if (i >= line.size() || line[i] != '{') return fail("FTP server entry must be a JSON object");
    ++i;
    detail::ws(line, i);
    if (i < line.size() && line[i] == '}') return fail("FTP server entry cannot be empty");

    bool sawServerId = false, sawHostName = false, sawUserName = false;
    for (;;) {
        std::string key;
        detail::ws(line, i);
        if (!detail::readJsonStr(line, i, &key)) return fail("invalid JSON key in FTP server entry");
        detail::ws(line, i);
        if (i >= line.size() || line[i] != ':') return fail("expected ':' after key in FTP server entry");
        ++i;
        detail::ws(line, i);
        if (i >= line.size()) return fail("unexpected end of FTP server entry");

        if (line[i] == '"') {
            std::string val;
            if (!detail::readJsonStr(line, i, &val) || val.find('\0') != std::string::npos) {
                wipeStr(&val);
                return fail("invalid string value in FTP server entry");
            }
            if (key == "display_name") out->displayName = std::move(val);
            else if (key == "host_name") { out->hostName = std::move(val); sawHostName = true; }
            else if (key == "user_name") { out->userName = std::move(val); sawUserName = true; }
            else if (key == "password") out->password = std::move(val);
            else if (key == "destination_dir") out->destinationDir = std::move(val);
            else {
                wipeStr(&val);
                return fail("unexpected string field or unknown key in FTP server entry");
            }
        } else if (line.compare(i, 4, "true") == 0) {
            i += 4;
            if (key == "password_exists") out->passwordExists = 1;
            else return fail("unexpected boolean field in FTP server entry");
        } else if (line.compare(i, 5, "false") == 0) {
            i += 5;
            if (key == "password_exists") out->passwordExists = 0;
            else return fail("unexpected boolean field in FTP server entry");
        } else if (std::isdigit(static_cast<unsigned char>(line[i]))) {
            uint64_t v = 0;
            if (!detail::parseUintField(line, i, &v)) return fail("invalid integer value in FTP server entry");
            if (key == "server_id") {
                if (v > UINT16_MAX) return fail("FTP server_id out of range");
                out->serverId = static_cast<uint16_t>(v);
                sawServerId = true;
            } else if (key == "service_type") {
                if (v > UINT8_MAX) return fail("FTP service_type out of range");
                out->serviceType = static_cast<uint8_t>(v);
            } else if (key == "port") {
                if (v > UINT16_MAX) return fail("FTP port out of range");
                out->portNumber = static_cast<uint16_t>(v);
            } else if (key == "password_exists") {
                if (v > 1) return fail("FTP password_exists must be 0 or 1");
                out->passwordExists = static_cast<uint8_t>(v);
            } else if (key == "passive_mode") {
                if (v > UINT8_MAX) return fail("FTP passive_mode out of range");
                out->passiveMode = static_cast<uint8_t>(v);
            } else if (key == "secure_protocol") {
                if (v > UINT8_MAX) return fail("FTP secure_protocol out of range");
                out->secureProtocol = static_cast<uint8_t>(v);
            } else if (key == "directory_hierarchy") {
                if (v > UINT8_MAX) return fail("FTP directory_hierarchy out of range");
                out->directoryHierarchy = static_cast<uint8_t>(v);
            } else if (key == "overwrite") {
                if (v > UINT8_MAX) return fail("FTP overwrite out of range");
                out->overwrite = static_cast<uint8_t>(v);
            } else if (key == "root_cert_error") {
                if (v > UINT8_MAX) return fail("FTP root_cert_error out of range");
                out->rootCertError = static_cast<uint8_t>(v);
            } else {
                return fail("unexpected integer field or unknown key in FTP server entry");
            }
        } else {
            return fail("unsupported value type in FTP server entry");
        }
        detail::ws(line, i);
        if (i < line.size() && line[i] == ',') { ++i; continue; }
        if (i < line.size() && line[i] == '}') { ++i; break; }
        return fail("malformed FTP server JSON object");
    }
    detail::ws(line, i);
    if (i != line.size()) return fail("trailing characters after FTP server JSON object");

    if (!sawServerId || out->serverId < 1 || out->serverId > kMaxFtpServers) {
        return fail("FTP server_id must be between 1 and 9");
    }
    if (out->serviceType != kServiceTypeFtp) return fail("FTP service_type must be 1");
    if (out->displayName.size() > 16) return fail("FTP display_name exceeds 16 bytes");
    if (!sawHostName || out->hostName.empty() || out->hostName.size() > 255) {
        return fail("FTP host_name must be 1 to 255 bytes");
    }
    if (out->portNumber < 1) return fail("FTP port must be between 1 and 65535");
    if (!sawUserName || out->userName.empty() || out->userName.size() > 64) {
        return fail("FTP user_name must be 1 to 64 bytes");
    }
    if (out->password.size() > 64) return fail("FTP password exceeds 64 bytes");
    if (out->passwordExists != 0 && out->password.empty()) {
        return fail("FTP password cannot be empty when Use Password is enabled");
    }
    if (out->destinationDir.size() > 128) return fail("FTP destination_dir exceeds 128 bytes");
    if (out->passiveMode < 1 || out->passiveMode > 2) return fail("FTP passive_mode out of range");
    if (out->secureProtocol < 1 || out->secureProtocol > 3) return fail("FTP secure_protocol out of range");
    if (out->directoryHierarchy < 1 || out->directoryHierarchy > 2) return fail("FTP directory_hierarchy out of range");
    if (out->overwrite < 1 || out->overwrite > 2) return fail("FTP overwrite out of range");
    if (out->rootCertError < 1 || out->rootCertError > 2) return fail("FTP root_cert_error out of range");
    return true;
}

inline bool readFtpServersFromStream(std::istream& in, std::vector<FtpServerItem>* out, std::string* why) {
    out->clear();
    std::set<uint16_t> seenIds;
    std::string line;
    while (std::getline(in, line)) {
        if (!line.empty() && line.back() == '\r') line.pop_back();
        size_t p = 0;
        detail::ws(line, p);
        if (p == line.size()) {
            wipeStr(&line);
            continue;
        }
        FtpServerItem item;
        const bool ok = parseFtpServerLine(line, &item, why);
        wipeStr(&line);
        if (!ok) {
            for (auto& s : *out) s.wipe();
            out->clear();
            return false;
        }
        if (out->size() >= kMaxFtpServers) {
            item.wipe();
            for (auto& s : *out) s.wipe();
            out->clear();
            *why = "too many FTP server entries (at most 9 allowed)";
            return false;
        }
        if (!seenIds.insert(item.serverId).second) {
            item.wipe();
            for (auto& s : *out) s.wipe();
            out->clear();
            *why = "duplicate FTP server_id in server list";
            return false;
        }
        out->push_back(std::move(item));
    }
    if (out->empty()) {
        *why = "expected at least one FTP server JSON line on stdin";
        return false;
    }
    return true;
}

}  // namespace ftp_server_json
