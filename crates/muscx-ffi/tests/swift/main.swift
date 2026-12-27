import Foundation

for _ in 0..<20 {
    let session = MuscxConnect(deviceId: "phone", name: "Phone", platform: .ios)
    try session.connected()
    precondition(!session.canPersistQueue())
    let state = #"{"revision":2,"active_device_id":"phone","playing":false,"position_ms":12000,"sent_at_ms":0,"current_index":1,"track_ids":["a","a"],"volume":70}"#
    let event = try session.applyIncoming(messageJson: "{\"type\":\"transfer\",\"transfer_id\":\"tx\",\"from_device_id\":\"pc\",\"autoplay\":true,\"state\":\(state)}", nowMs: 900)
    guard case let .transferReceived(_, _, _, received, _) = event else { fatalError("Missing transfer") }
    precondition(received.trackIds == ["a", "a"] && received.currentIndex == 1)
    let ack = try session.transferReadyJson(transferId: "tx")
    precondition(ack != nil)
    precondition(!session.canPersistQueue())
    let committed = state.replacingOccurrences(of: "\"revision\":2", with: "\"revision\":3")
    _ = try session.applyIncoming(messageJson: "{\"type\":\"state\",\"state\":\(committed)}", nowMs: 1000)
    precondition(session.canPersistQueue())
    for json in ["invalid", String(repeating: " ", count: 1_048_577)] {
        do { _ = try session.applyIncoming(messageJson: json, nowMs: 0); fatalError("Accepted invalid input") }
        catch is MuscxCoreError { }
        do { _ = try session.applyIncomingJson(messageJson: json, nowMs: 0); fatalError("Accepted invalid input") }
        catch is MuscxCoreError { }
    }
    try session.disconnected()
    precondition(!session.canPersistQueue())
    try session.connected()
    precondition(!session.canPersistQueue())
}
print("Swift native ABI smoke passed")
