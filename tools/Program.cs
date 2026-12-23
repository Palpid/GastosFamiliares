using BCrypt.Net;

var hash = "$2a$11$p6HTgnkh121sjtt1JhO6y..q3RPzfgoRiQmnfztcqTgpyXmORBFEu";
var result = BCrypt.Net.BCrypt.Verify("admin123", hash);
Console.WriteLine($"Verify admin123 against hash: {result}");

// Also generate fresh and verify
var newHash = BCrypt.Net.BCrypt.HashPassword("admin123");
var newResult = BCrypt.Net.BCrypt.Verify("admin123", newHash);
Console.WriteLine($"Fresh hash verify: {newResult}");
Console.WriteLine($"New hash: {newHash}");
