#pragma once
// Shared LAN pre-Connect / SSH trust verification and USB attempt helpers for camlink and camset_probe.
// Caller includes camera_net.h and sdk_session.h before this header.

#include <chrono>
#include <filesystem>
#include <string>
#include <thread>
#include <vector>

namespace sdk_connect {

using namespace std::chrono_literals;

struct LanPrepared {
    bool ok = false;
    std::string cause;
    std::string error;
    std::vector<std::string> differ;
    SCRSDK::ICrCameraObjectInfo* info = nullptr;
    SCRSDK::ICrCameraObjectInfo* made = nullptr;
    Login login;
    bool ssh = false;
    std::string sdkMac;
    std::string seenMac;
    std::string envMac;
    std::filesystem::path dir;
    std::filesystem::path trustedFile;
    sdk_session::Fingerprint fp;
    TrustCheck trust;
};

struct UsbAttemptResult {
    SCRSDK::ICrCameraObjectInfo* info = nullptr;
    SCRSDK::CrError enumErr = SCRSDK::CrError_None;
};

// Shared LAN discovery, login selection, optional makeAt fallback, reachability check, fingerprint read, and
// known_cameras.json trust verification. Each caller supplies thin callbacks so output text and cause formatting stay
// identical between camlink (JSON) and camset_probe (plain stdout/stderr).
template <class SeenFn, class AfterSearchFn, class ReachableFn, class NoteFn, class TrustFn>
inline LanPrepared prepareLan(const std::string& ip,
                              const std::string& modelName,
                              CrInt8u searchSeconds,
                              bool requireCredsWhenSsh,
                              bool checkTcpBeforeFingerprint,
                              SCRSDK::ICrEnumCameraObjectInfo** enumOut,
                              SeenFn seenFn,
                              AfterSearchFn afterSearchFn,
                              ReachableFn reachableFn,
                              NoteFn noteFn,
                              TrustFn trustFn) {
    LanPrepared out;
    unsigned b[4];
    if (!ipv4Bytes(ip, b)) {
        out.cause = "bad_address";
        out.error = "not an IPv4 address: " + ip;
        return out;
    }
    out.dir = camsetDir();
    const Credentials creds = readCredentials(out.dir);
    if (creds.open) {
        out.cause = "credentials_file_open";
        out.error = openToOthersText(creds.file);
        return out;
    }
    out.info = sdk_session::searchAt(enumOut, searchSeconds, ip, seenFn);
    out.envMac = macKey(envText("CAMSET_MAC"));
    out.sdkMac = macKey(sdkMacText(out.info));
    out.seenMac = neighbourMac(ip);
    out.login = chooseLogin(creds.text, out.sdkMac, out.seenMac, out.envMac);
    out.ssh = !out.login.user.empty();
    afterSearchFn(out);
    if (!out.info) {
        std::string reachErr;
        if (!reachableFn(out.ssh, &reachErr)) {
            out.cause = "no_answer";
            out.error = reachErr;
            return out;
        }
        SCRSDK::CrError err = SCRSDK::CrError_None;
        out.made = sdk_session::makeAt(b, ip, modelName, out.envMac, out.ssh, noteFn, &err);
        if (!out.made) {
            out.cause = "connect_failed";
            out.error = "camera object: " + CrErrorString(err);
            return out;
        }
        out.info = out.made;
    }
    if (requireCredsWhenSsh && out.info->GetSSHsupport() && !out.ssh) {
        out.cause = "credentials_missing";
        out.error = "the camera asks for access authentication and no user name is saved in ~/.config/camset/network.json";
        return out;
    }
    out.trustedFile = out.dir / "known_cameras.json";
    if (out.ssh) {
        if (checkTcpBeforeFingerprint && out.info == out.made && !tcpReachable(ip, 22, 3000)) {
            out.cause = "no_answer";
            out.error = "camera did not answer at " + ip + " within 3 s";
            return out;
        }
        if (const SCRSDK::CrError err = sdk_session::readFingerprint(out.info, &out.fp)) {
            out.cause = "no_answer";
            out.error = "fingerprint: " + CrErrorString(err);
            return out;
        }
        Trusted trusted;
        std::string trustErr;
        if (!loadTrustedFile(out.trustedFile, &trusted, &trustErr)) {
            out.cause = "known_cameras_unreadable";
            out.error = trustedUnreadableText(out.trustedFile) + " (" + trustErr + ")";
            return out;
        }
        out.trust = checkTrust(trusted, out.fp.text(), {out.sdkMac, out.seenMac, neighbourMac(ip), out.envMac}, ip);
        trustFn(out);
        if (out.trust.verdict == "changed") {
            out.cause = "camera_changed";
            out.differ = out.trust.differ;
            out.error = cameraChangedText(ip, out.trustedFile);
            return out;
        }
    }
    out.ok = true;
    return out;
}

// One USB enumeration attempt: releases macOS camera service before EnumCameraObjects, and releases it again right
// before Connect() when a USB camera is found (launchd may relaunch ptpcamerad quickly).
inline UsbAttemptResult findUsbAttempt(int attempt, SCRSDK::ICrEnumCameraObjectInfo** enumOut) {
    UsbAttemptResult res;
    sdk_session::releaseFromMacCameraService(300ms);
    if (*enumOut) {
        (*enumOut)->Release();
        *enumOut = nullptr;
    }
    const CrInt8u enumSec = (attempt == 1) ? 1 : 2;
    res.enumErr = SCRSDK::EnumCameraObjects(enumOut, enumSec);
    res.info = (res.enumErr == SCRSDK::CrError_None) ? sdk_session::firstUsbCamera(*enumOut) : nullptr;
    return res;
}

}  // namespace sdk_connect
