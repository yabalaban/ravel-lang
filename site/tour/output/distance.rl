type Distance = { meters: Int }
local let unit = "m"

extension fn encode(self: Distance) { self.meters }
extension fn display(self: Distance) { "\(self.meters) \(unit)" }
extension fn debug(self: Distance) { "Distance(\(self.meters))" }
