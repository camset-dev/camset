// SPDX-License-Identifier: MIT
// camera_net_test: checks the parts of camera_net.h that need no camera and no SDK: the address and MAC address text,
// where the files are, the credentials file and its login lookup, the kept fingerprints (known_cameras.json) and the
// model table. Made-up addresses only.
//   c++ -std=c++17 -Wall -Wextra -I kit/common kit/common/camera_net_test.cpp -o /tmp/camera_net_test && /tmp/camera_net_test
#include "camera_net.h"

#include <chrono>
#include <cstdlib>
#include <iostream>

static int failures = 0;
#define CHECK(x) do { if (!(x)) { ++failures; std::cerr << __FILE__ << ":" << __LINE__ << ": not true: " #x "\n"; } } while (0)

struct FakeCameraInfo {
    const char* mac = nullptr;
    unsigned size = 0;
    const char* GetMACAddressChar() const { return mac; }
    unsigned GetMACAddressCharSize() const { return size; }
};

// The SDK's model list as lanModel reads it, made up here so the test needs none of the SDK.
namespace fake {
enum Models : unsigned {
    CrCameraDeviceModel_ILCE_9M2 = 1, CrCameraDeviceModel_ILCE_1, CrCameraDeviceModel_ILME_FX3, CrCameraDeviceModel_ILME_FX30,
    CrCameraDeviceModel_ILME_FX6, CrCameraDeviceModel_ILX_LR1, CrCameraDeviceModel_MPC_2610, CrCameraDeviceModel_ILCE_9M3,
    CrCameraDeviceModel_ILCE_1M2, CrCameraDeviceModel_ILME_FX3A,
    CrCameraDeviceModel_ILCE_7RM6, CrCameraDeviceModel_ILCE_7RM5, CrCameraDeviceModel_ILCE_7CR, CrCameraDeviceModel_ILCE_7SM3,
    CrCameraDeviceModel_ILCE_7M5, CrCameraDeviceModel_ILCE_7M4, CrCameraDeviceModel_ILCE_7CM2, CrCameraDeviceModel_ILCE_6700,
    CrCameraDeviceModel_ILME_FX2, CrCameraDeviceModel_ILME_FR7, CrCameraDeviceModel_BRC_AM7,
    CrCameraDeviceModel_PXW_Z300, CrCameraDeviceModel_PXW_Z380, CrCameraDeviceModel_PXW_Z200, CrCameraDeviceModel_HXR_NX800,
    CrCameraDeviceModel_ZV_E1, CrCameraDeviceModel_ZV_E10M2, CrCameraDeviceModel_DSC_RX1RM3,
};
}

int main() {
    CHECK(macKey("0a-1b-2c-3d-4e-5f") == "0A:1B:2C:3D:4E:5F");
    CHECK(macKey("00:00:00:00:00:00").empty());
    // the address and the MAC address as the SDK takes them, for a camera object made from the address
    unsigned b[4];
    CHECK(ipv4Bytes("192.168.1.50", b) && ipv4Value(b) == 0x3201A8C0u);   // the first number in the lowest byte
    CHECK(!ipv4Bytes("192.168.1.256", b) && !ipv4Bytes("1.2.3.4.5", b) && !ipv4Bytes(" 1.2.3.4", b));
    unsigned char mac[6] = {9, 9, 9, 9, 9, 9};
    CHECK(macBytes("0a-1b-2c-3d-4e-5f", mac) && mac[0] == 0x0A && mac[5] == 0x5F);
    CHECK(!macBytes("not a mac", mac) && mac[0] == 0 && mac[5] == 0);
    CHECK(trimmed("  ILCE-1M2 \r\n") == "ILCE-1M2" && trimmed(" \t ").empty());

    // the login: sdkMac > seenMac > envMac > default > none (RFC 7042 documentation MACs)
    const std::string creds = R"({"user": "d", "password": "dp", "cameras": {"00:11:22:33:44:55": {"name": "x", "user": "c", "password": "cp"}, "00:00:5E:00:53:01": {"user": "s", "password": "sp"}, "00:00:5E:00:53:02": {"user": "e", "password": "ep"}}})";
    CHECK(chooseLogin(creds, "", "", "00:11:22:33:44:55").user == "c");
    CHECK(chooseLogin(creds, "00:11:22:33:44:55", "00:00:5E:00:53:01", "00:00:5E:00:53:02").under == "sdk_mac");
    CHECK(chooseLogin(creds, "00:00:5E:00:53:FF", "00:00:5E:00:53:01", "00:00:5E:00:53:02").under == "neighbour_mac");
    CHECK(chooseLogin(creds, "00:00:5E:00:53:FF", "00:00:5E:00:53:FE", "00:00:5E:00:53:02").under == "CAMSET_MAC");
    CHECK(chooseLogin(creds, "", "", "AA:BB:CC:DD:EE:FF").from == "default");
    CHECK(chooseLogin("", "00:11:22:33:44:55", "", "").from.empty());

    // narrow() and sdkMacText()
    const char bounded[5] = {'0', 'A', ':', '1', 'B'};
    CHECK(narrow(bounded, 5) == "0A:1B");
    const wchar_t wbuf[] = {L'I', L'L', L'C', 0x00E9, L'2', L'\0'};
    CHECK(narrow(wbuf) == "ILC?2");
    CHECK(narrow<char>(nullptr) == "");
    const char rawMac[6] = {'A', 'A', ':', 'B', 'B', 'X'};
    const FakeCameraInfo fakeBounded{rawMac, 5}, fakeNul{"00:11:22:33:44:55", 0};
    CHECK(sdkMacText(&fakeBounded) == "AA:BB");
    CHECK(sdkMacText(&fakeNul) == "00:11:22:33:44:55");
    CHECK(sdkMacText<FakeCameraInfo>(nullptr).empty());

    // JSON escapes including surrogate pairs and nesting depth guard (> 16)
    const Login esc = chooseLogin(R"({"user": "\u0041\uD83D\uDE00", "password": "p"})", "", "", "");
    CHECK(esc.from == "default" && esc.user == "A\xF0\x9F\x98\x80");
    {
        std::map<std::string, std::string> deepOut;
        std::string deepJson(18, '[');
        deepJson += std::string(18, ']');
        size_t pos = 0;
        CHECK(!creds::value(deepJson, pos, "", deepOut));
    }

    // the kept fingerprints: read, compared, kept, written and read back
    Trusted t;
    CHECK(parseTrusted(R"({"by_mac": {"00:11:22:33:44:55": "SHA256:first"}, "by_address": {"192.168.1.50": "SHA256:first"}})", &t));
    CHECK(t.byMac.size() == 1 && t.byAddress.size() == 1);
    Trusted empty;
    CHECK(parseTrusted("", &empty) && empty.byMac.empty());
    CHECK(!parseTrusted("not json", &empty) && empty.byAddress.empty());
    // the same camera, by its MAC address or (no MAC address known) by its address
    CHECK(checkTrust(t, "SHA256:first", {"00:11:22:33:44:55"}, "192.168.1.99").verdict == "same");
    CHECK(checkTrust(t, "SHA256:first", {}, "192.168.1.50").verdict == "same");
    // another key under a kept MAC address: refused, whatever the address says
    TrustCheck c = checkTrust(t, "SHA256:other", {"", "00:11:22:33:44:55"}, "192.168.1.50");
    CHECK(c.verdict == "changed" && c.differ.size() == 1 && c.differ[0] == "00:11:22:33:44:55");
    // something new at a kept address (a MAC address never seen, as when another device claims it): refused
    c = checkTrust(t, "SHA256:other", {"0A:1B:2C:3D:4E:5F"}, "192.168.1.50");
    CHECK(c.verdict == "changed" && c.differ.size() == 1 && c.differ[0] == "192.168.1.50");
    // a kept MAC address that matches decides, even where the address held another camera
    CHECK(checkTrust(t, "SHA256:first", {"00:11:22:33:44:55"}, "192.168.1.60").verdict == "same");
    // a camera never met: new; an empty fingerprint never matches
    CHECK(checkTrust(t, "SHA256:new", {"0A:1B:2C:3D:4E:5F"}, "192.168.1.77").verdict == "new");
    CHECK(checkTrust(t, "", {"00:11:22:33:44:55"}, "").verdict == "changed");

    // kept after a connection: under each MAC address and the address; the camera's old address is dropped
    trustCamera(t, "SHA256:first", {"00:11:22:33:44:55", "0a:1b:2c:3d:4e:5f", ""}, "192.168.1.60");
    CHECK(t.byMac.size() == 2 && t.byMac["0A:1B:2C:3D:4E:5F"] == "SHA256:first");
    CHECK(t.byAddress.size() == 1 && t.byAddress.count("192.168.1.60") == 1);
    trustCamera(t, "", {"AA:BB:CC:DD:EE:FF"}, "192.168.1.20");
    CHECK(t.byMac.count("AA:BB:CC:DD:EE:FF") == 0);
    t.byAddress["192.168.1.20"] = "line \"two\"\nwith a \\ backslash";
    Trusted back;
    CHECK(parseTrusted(trustedText(t), &back));
    CHECK(back.byMac == t.byMac && back.byAddress == t.byAddress);

    CHECK(fingerprintText("SHA256:abc\n\0junk", 16) == "SHA256:abc");
    CHECK(fingerprintText("SHA256:abc", 6) == "SHA256");

    // the file: written whole and private, read back (unique temp dir per run)
    namespace fs = std::filesystem;
    const auto stamp = std::to_string(std::chrono::steady_clock::now().time_since_epoch().count());
    const fs::path root = fs::temp_directory_path() / ("camera_net_test_" + stamp);
    const fs::path dir = root / "camset";
    std::error_code ec;
    fs::remove_all(root, ec);
    CHECK(writePrivateFile(dir / "known_cameras.json", trustedText(t)));
    Trusted fromDisk;
    CHECK(loadTrustedFile(dir / "known_cameras.json", &fromDisk) && fromDisk.byMac == t.byMac);
    CHECK(!fs::exists(dir / ".known_cameras.json.part"));
#ifndef _WIN32
    CHECK(!openToOthers(dir / "known_cameras.json"));
    CHECK((fs::status(dir).permissions() & (fs::perms::group_all | fs::perms::others_all)) == fs::perms::none);
    fs::permissions(dir / "known_cameras.json", fs::perms::group_read | fs::perms::others_read, fs::perm_options::add);
    CHECK(openToOthers(dir / "known_cameras.json"));
#endif
    CHECK(!openToOthers(dir / "no_such_file.json"));
    CHECK(openToOthersText(dir / "network.json").find((dir / "network.json").u8string()) != std::string::npos);
    CHECK(trustedUnreadableText(dir / "known_cameras.json").find((dir / "known_cameras.json").u8string()) != std::string::npos);

    // kept again after a connection: read, the camera added, written back whole
    CHECK(keepTrusted(dir / "kept.json", "SHA256:kept", {"0a:1b:2c:3d:4e:5f"}, "192.168.1.60"));
    Trusted kept;
    CHECK(loadTrustedFile(dir / "kept.json", &kept));
    CHECK(kept.byMac.at("0A:1B:2C:3D:4E:5F") == "SHA256:kept" && kept.byAddress.at("192.168.1.60") == "SHA256:kept");
    const std::string changed = cameraChangedText("192.168.1.60", dir / "kept.json");
    CHECK(changed.find("192.168.1.60") != std::string::npos && changed.find("were not sent") != std::string::npos &&
          changed.find((dir / "kept.json").u8string()) != std::string::npos);

    // the credentials file: read when private, not read when others may read it, nothing without a folder
    CHECK(writePrivateFile(dir / "network.json", creds));
    Credentials c1 = readCredentials(dir);
    CHECK(!c1.open && c1.text == creds && c1.file == dir / "network.json");
#ifndef _WIN32
    fs::permissions(dir / "network.json", fs::perms::others_read, fs::perm_options::add);
    c1 = readCredentials(dir);
    CHECK(c1.open && c1.text.empty());
#endif
    CHECK(readCredentials(fs::path()).text.empty() && readCredentials(dir / "none").text.empty());
    fs::remove_all(root, ec);

#ifndef _WIN32
    // where the files are: under HOME (USERPROFILE is Windows'), none without one
    const std::string home = envText("HOME");
    setenv("HOME", "/home/user", 1);
    CHECK(homeDir() == fs::path("/home/user") && camsetDir() == fs::path("/home/user/.config/camset"));
    unsetenv("HOME");
    CHECK(homeDir().empty() && camsetDir().empty() && envText("HOME").empty());
    if (!home.empty()) setenv("HOME", home.c_str(), 1);
#endif

    // the body reached by its address (Ethernet or Wi-Fi)
    fake::Models m{};
    CHECK(lanModel("ILME-FX3", &m) && m == fake::CrCameraDeviceModel_ILME_FX3);
    CHECK(lanModel("ILCE-1", &m) && m == fake::CrCameraDeviceModel_ILCE_1);
    CHECK(lanModel("ILCE-7M4", &m) && m == fake::CrCameraDeviceModel_ILCE_7M4);
    CHECK(lanModel("ILCE-7RM5", &m) && m == fake::CrCameraDeviceModel_ILCE_7RM5);
    CHECK(lanModel("ILCE-6700", &m) && m == fake::CrCameraDeviceModel_ILCE_6700);
    CHECK(lanModel("ZV-E1", &m) && m == fake::CrCameraDeviceModel_ZV_E1);
    CHECK(!lanModel("", &m) && m == fake::CrCameraDeviceModel_ILCE_1M2);
    CHECK(!lanModel("ILCE-7M9", &m) && m == fake::CrCameraDeviceModel_ILCE_1M2);
    CHECK(lanModelNote("", "192.168.1.50").find("unknown") != std::string::npos);

    // macOS ARP table parsing (`arp -n <ip>` / `arp -an`)
    CHECK(parseMacArpOutput("? (192.168.1.50) at 0:11:22:33:44:55 on en0 ifscope [ethernet]\n", "192.168.1.50") == "00:11:22:33:44:55");
    // Multi-interface output where an earlier interface is incomplete and a later Wi-Fi interface answers
    CHECK(parseMacArpOutput(
        "? (192.168.1.50) at (incomplete) on en5 ifscope [ethernet]\n"
        "? (192.168.1.50) at a:1b:2c:3d:4e:5f on en0 ifscope [ethernet]\n",
        "192.168.1.50") == "0A:1B:2C:3D:4E:5F");
    // Prefix IP match must not collide (192.0.2.5 vs 192.0.2.50)
    CHECK(parseMacArpOutput(
        "? (192.0.2.50) at 0:1a:2b:3c:4d:5e on en0 ifscope [ethernet]\n"
        "? (192.0.2.5) at aa:bb:cc:dd:ee:ff on en0 ifscope [ethernet]\n",
        "192.0.2.5") == "AA:BB:CC:DD:EE:FF");
    // Broadcast, all-zero, and incomplete-only entries are ignored
    CHECK(parseMacArpOutput("? (192.168.1.50) at ff:ff:ff:ff:ff:ff on en0 ifscope [ethernet]\n", "192.168.1.50").empty());
    CHECK(parseMacArpOutput("? (192.168.1.50) at 0:0:0:0:0:0 on en0 ifscope [ethernet]\n", "192.168.1.50").empty());
    CHECK(parseMacArpOutput("? (192.168.1.50) at (incomplete) on en0 ifscope [ethernet]\n", "192.168.1.50").empty());
    CHECK(parseMacArpOutput("? (192.168.1.50) at 1:2:3:4:5:6:7 on en0\n", "192.168.1.50").empty());
    CHECK(parseMacArpOutput("? (192.168.1.50) at 1:2:3:4:5:6: on en0\n", "192.168.1.50").empty());

    // Wave 1 Item 5: corrupt/non-object/trailing-comma/trailing-garbage trusted JSON fails closed without overwriting
    {
        Trusted parsed;
        CHECK(!parseTrusted("{\"by_mac\":{\"AA:BB:CC:DD:EE:FF\":\"deadbeef\",}}", &parsed));
        CHECK(!parseTrusted("{\"by_mac\":{\"AA:BB\"", &parsed));
        CHECK(!parseTrusted("[]", &parsed));
        CHECK(!parseTrusted("{\"by_mac\":{}} trailing", &parsed));
        CHECK(parseTrusted("", &parsed) && parsed.byMac.empty() && parsed.byAddress.empty());
        CHECK(parseTrusted("{\"by_mac\":{\"AA:BB:CC:DD:EE:FF\":\"deadbeef\"},\"by_address\":{\"192.0.2.1\":\"deadbeef\"}}", &parsed));
        CHECK(parsed.byMac.size() == 1 && parsed.byAddress.size() == 1);

        std::error_code tec;
        const std::filesystem::path tdir = std::filesystem::temp_directory_path() / ("camset_trusted_test_" + stamp);
        std::filesystem::remove_all(tdir, tec);
        std::filesystem::create_directories(tdir, tec);
        std::filesystem::path bad = tdir / "known_cameras.json";
        for (const std::string& raw : std::vector<std::string>{
                 "", "{corrupt", "[]", "{\"by_mac\":{}} trailing",
                 "{\"by_mac\":{\"AA:BB:CC:DD:EE:FF\":\"deadbeef\",}}"}) {
            {
                std::ofstream f(bad, std::ios::binary | std::ios::trunc);
                f << raw;
            }
            Trusted out;
            std::string err;
            CHECK(!loadTrustedFile(bad, &out, &err) && !err.empty());
            CHECK(!keepTrusted(bad, "deadbeef", {"AA:BB:CC:DD:EE:FF"}, "192.0.2.1"));
            std::ifstream f(bad, std::ios::binary);
            std::string after((std::istreambuf_iterator<char>(f)), std::istreambuf_iterator<char>());
            CHECK(after == raw);
        }
        std::filesystem::remove_all(tdir, tec);
    }

    // Fast non-blocking TCP reachability pre-check (avoids 75 s OS SYN stall on unreachable camera IPs)
    {
        CHECK(!tcpReachable("not-an-ip", 22, 100));
        CHECK(!tcpReachable("127.0.0.1", 0, 100));
#ifndef _WIN32
        int srv = socket(AF_INET, SOCK_STREAM, 0);
        CHECK(srv >= 0);
        if (srv >= 0) {
            sockaddr_in sa{};
            sa.sin_family = AF_INET;
            sa.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
            sa.sin_port = 0;
            CHECK(bind(srv, reinterpret_cast<const sockaddr*>(&sa), sizeof sa) == 0);
            CHECK(listen(srv, 1) == 0);
            socklen_t slen = sizeof sa;
            CHECK(getsockname(srv, reinterpret_cast<sockaddr*>(&sa), &slen) == 0);
            const uint16_t port = ntohs(sa.sin_port);
            CHECK(port > 0);
            CHECK(tcpReachable("127.0.0.1", port, 500));
            close(srv);
            CHECK(!tcpReachable("127.0.0.1", port, 300));
        }
#endif
    }

    {
        // Wave 2: wipeString zeroing & nullptr safety, relative/whitespace HOME rejection, zero .part leftovers.
        std::string secret = "top_secret_cam_pw_123";
        wipeString(secret);
        CHECK(secret.empty());
        wipeString(static_cast<std::string*>(nullptr));

#ifndef _WIN32
        const std::string savedHome = envText("HOME");
        setenv("HOME", "relative/path", 1);
        CHECK(homeDir().empty());
        setenv("HOME", "   ", 1);
        CHECK(homeDir().empty());
        if (!savedHome.empty()) setenv("HOME", savedHome.c_str(), 1);
        else unsetenv("HOME");
#endif

        const auto wave2Stamp = std::to_string(std::chrono::steady_clock::now().time_since_epoch().count());
        const std::filesystem::path partDir =
            std::filesystem::temp_directory_path() / ("camera_net_wave2_" + wave2Stamp);
        std::error_code wave2Ec;
        std::filesystem::remove_all(partDir, wave2Ec);
        CHECK(writePrivateFile(partDir / "known_cameras.json", "{}"));
        size_t entryCount = 0;
        bool sawKnown = false;
        bool sawPart = false;
        for (const auto& entry : std::filesystem::directory_iterator(partDir, wave2Ec)) {
            ++entryCount;
            const std::string fname = entry.path().filename().string();
            if (fname == "known_cameras.json") sawKnown = true;
            if (fname.find(".part") != std::string::npos) sawPart = true;
        }
        CHECK(entryCount == 1 && sawKnown && !sawPart);
        std::filesystem::remove_all(partDir, wave2Ec);
    }

    // Wave 3: adversarial JSON / credential / ARP fuzz corpus (must fail closed with zero UB/ASan errors).
    {
        using namespace std::string_literals;
        Trusted fuzzTrusted;
        const std::vector<std::string> badJsons = {
            "",
            "{",
            "null",
            "42",
            "\"str\"",
            std::string(200, '{'),
            "{\"by_mac\":{\"00:11:22:33:44:55\":\"\\uZZZZ\"}}",
            "{\"by_mac\":{\"00:11:22:33:44:55\":\"ok\"},\"extra\":",
            "{\"by_mac\":{\"AA:BB:CC:DD:EE:FF\":\"x\0y\"}}"s,
            "{\"by_mac\":{\"not-a-mac\":\"fp\"},\"by_address\":{\"\":\"fp\"}} trailing",
            "{\"by_mac\":[1,2,3],\"by_address\":123}",
        };
        for (const std::string& raw : badJsons) {
            (void)parseTrusted(raw, &fuzzTrusted);
        }
        Trusted badMacOnly;
        CHECK(parseTrusted("{\"by_mac\":{\"not-a-mac\":\"fp\"},\"by_address\":{\"\":\"fp\"}}", &badMacOnly));
        CHECK(badMacOnly.byMac.empty() && badMacOnly.byAddress.empty());

        for (const std::string& badArp : std::vector<std::string>{
                 "",
                 "? (192.168.1.50) at ",
                 "? (192.168.1.50) at zz:zz:zz:zz:zz:zz on en0",
                 "? (192.168.1.500) at 00:11:22:33:44:55 on en0",
                 "? (192.168.1.50) at \0:11:22:33:44:55"s,
                 "? (192.168.1.50) at ff:ff:ff:ff:ff:ff (incomplete)",
             }) {
            CHECK(parseMacArpOutput(badArp, "192.168.1.50").empty());
        }
        // Wave 1: pickLogin rejects corrupt JSON and unpaired UTF-16 surrogates cleanly.
        CHECK(pickLogin("{\"user\":\"alice\",\"password\":\"pw\"", "").user.empty());
        CHECK(pickLogin("{\"user\":\"bad\\uD800\",\"password\":\"pw\"}", "").user.empty());
        CHECK(pickLogin("{\"user\":\"bad\\uDC00\",\"password\":\"pw\"}", "").user.empty());
        CHECK(pickLogin("{\"user\":\"ok\\uD83D\\uDE00\",\"password\":\"pw\"}", "").from == "default");
    }

    if (failures) { std::cerr << failures << " check(s) failed\n"; return 1; }
    std::cout << "camera_net: all checks passed\n";
    return 0;
}
